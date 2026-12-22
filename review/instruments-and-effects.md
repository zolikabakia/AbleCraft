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

### - [x] 807. A held Multi Sampler note jumps to another slice when zones sharing one sample are deleted or reordered (#510 again: the sample-address check doesn't catch it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:25 UTC, commit `3bf2903a` (Cycle 4 medium review, part 3)
- **Fixed:** 2026-12-22 19:18 UTC. As review/solutions.md: each voice keeps its sample's address and its zone's part (start, end, loop start, looped); `zone_clear` marks the zones re-sent and `rebind_voices` runs before the next block (or at the next `zone_clear` if one comes first, while the old samples still live): a voice keeps its zone if it still plays that part, else moves to the first zone that does (over its key first), else with as many zones as before and its sample at its number plays on with the edited zone, else stops. The stop loop in `set_sample` is gone (it stopped a voice whose zone had only moved), so `a_replaced_sample_stops_its_notes` now checks the stop after the next block, before anything is heard (src/multisamp.rs).
- **To verify:** `multisamp::tests::a_held_slice_plays_on_when_other_slices_go_or_move` (three slices of one sample, slice 3 held: slice 1 deleted, and the slices reordered, the output equals an untouched sampler's and the voice is on slice 3's new number; fails on the old code); `a_replaced_sample_stops_its_notes` and the other Multi Sampler tests pass.

`src/multisamp.rs:337`: A voice keeps only its zone's index (`v.zone`) and the sample's address, so after `zone_clear` and a resend with zones removed or reordered, the voice reads whichever zone now sits at that index. The sample-address check added for #510 doesn't catch it when zones share one sample, as slices always do: holding slice 3 and deleting slice 1 makes the held voice play inside old slice 4. Found again after #510's fix: held back from the next fix run.

**Fix:** Keep the zone's start/end/loop/root in the voice, or a zone identity, and stop voices whose zone changed.

### - [ ] 808. The Drum Sampler Kit can panic on the audio thread when a pad's right channel is shorter than its left (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:35 UTC, commit `16377d7c` (Cycle 4 medium review, part 4)
- **Re-checked:** 2026-12-22 11:30 UTC (fix run 5), not reproduced, so not fixed: the kit (`KitPlayer`, `src/fx.rs`) takes a voice's end from `SampleSource::frames()`, which by the trait's promise and its default is the *shortest* channel's length (`vendor/soundcraft-dsp/src/lib.rs`), and every source it is given is a `SampleBuffer` using that default. (`AudioData::frames()` is channel 0's length, but the kit doesn't use it.) The test `fx::kit_tests::a_pad_with_a_short_right_channel_plays_without_reading_past_it` (a 4000-frame left and 100-frame right channel) passes on the unchanged code: the voice stops at frame 100 with no read past it. Only a `SampleSource` that overrides `frames()` against the trait's promise could break it; there is none. Kept as a guard. For the reviewer: close it as not a bug, or say which source reaches the kit with a longer `frames()`.

`src/fx.rs:1371`: `process` checks only `idx + 1 >= src.frames()`, and `frames()` is channel 0's length, then reads `r[idx + 1]` from channel 1. A stereo pad sample whose channel 1 has fewer frames (a truncated or odd file, or a SampleSource built by hand) indexes out of bounds once the voice passes channel 1's end, and the audio thread panics. Grain checks every channel's length for this (src/grain.rs:1121).

**Fix:** Limit the end to the shortest channel (`src.frames().min(l.len()).min(r.len())`), or skip a pad whose channels differ.

### - [x] 832. The Saturating Limiter hard-clips a slightly smaller peak arriving within the lookahead after a bigger one (#128 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 14:05 UTC, commit `d766ddb8` (Cycle 5 medium review, part 4)
- **Fixed:** 2026-12-22 19:26 UTC. As review/solutions.md: the single `hold` counter is gone; the gain's target is the lowest any sample still in the lookahead wants (`SatLimiter::window_min`, a running minimum over the last lookahead + 1 samples in a fixed ring sized in `prepare`, emptied in `reset`; no memory asked for on the audio thread). The gain drops to it at once and releases toward it. A lone peak gives the same curve as before (the golden sound test is unchanged); Lookahead off is a window of one sample, as before (src/fx4.rs).
- **To verify:** `fx4::lookahead_tests::a_second_peak_in_the_lookahead_is_held_down_too` (48 kHz, Release 5 ms, Ceiling 0 dB: a 2.0 click, then 1.98 100 samples later: both under the ceiling, the second at about 0.993, not clipped onto 1.0 as on the old code); `a_peak_seen_ahead_is_held_down` and the golden sound test pass unchanged.

`src/fx4.rs:1619`: A new hold starts only when `want <= self.env`. A peak just above env only counts the old hold down; release starts once the big peak has left the line while the smaller one still needs more reduction, and `.clamp(-ceil, ceil)` clips it flat. Peaks of 2.0 and 1.98 100 samples apart (48 kHz, Release 5 ms): the second comes out at about 1.33 and is clipped to 1.0. #128's fix covers one peak.

**Fix:** Restart the hold for any over-ceiling peak seen while holding, or hold the minimum `want` over the lookahead window. Test: two close peaks both come out at or below the ceiling without a flat-clipped sample.

### - [x] 847. A warped Multi Sampler zone that loops ignores its loop start and loops the whole part (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 21:15 UTC. One rule, `loop_back`: a place past the end of a looped part goes back to the loop's start plus what it went past by (more than once round for a step longer than the loop, #771). The warped branch of `process` now loops by it instead of `v.t -= len`, and the unwarped branch uses the same function instead of its own copy (src/multisamp.rs). The golden sound test is unchanged.
- **To verify:** `multisamp::tests::a_warped_looped_zone_loops_from_its_loop_start` (a warped looping zone with its loop start halfway, held for one pass and a fifth: after the wrap it reads from frame 24,000 on; on the old code from about frame 128).

`src/multisamp.rs:393`: The warp branch of `process` wraps with `v.t -= len`; the unwarped branch wraps to `z.loop_start` (`v.pos -= len - ls`). A SoundFont/SFZ zone with a sustain loop halfway in, with Warp on, replays its attack every pass.

**Fix:** In the warp branch wrap `v.t` back to `ls = (z.loop_start as f64).min(len - 1.0)` as the unwarped branch does. Test: a warped looping zone with loop_start at half plays the second half only after the first pass.

### - [x] 848. Stacks writes the wrong chords: its ladder starts at Lowest, not the key's root (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 21:20 UTC. As the Fix line: Stacks' chord ladder starts at the first pitch at or above Lowest whose pitch class is the key's root (`ctx.root`, the Set's key), and the `let _ = ctx.root;` line is gone (src/transform.rs).
- **To verify:** `transform::tests::stacks_builds_its_chords_on_the_key` (C major, Lowest 55, I-IV-V-I: C, F, G and C triads; on the old code G, C, D, G).

`src/transform.rs:499`: The chord ladder is `scale_pitches(ctx, low, 24)` from the Lowest pitch; `ctx.root` is read only by `let _ = ctx.root;` (line 518) to silence a warning. In C major with Lowest G3, I-IV-V-I comes out as G-B-D, C-E-G, D-F-A, G-B-D (V-I-ii-V).

**Fix:** Start the ladder at the first pitch at or above Lowest whose pitch class is `ctx.root`; delete the `let _` line. Test: C major, Lowest 55, I-IV-V-I gives C, F, G, C triads.

### - [x] 849. Granular: later notes of a chord can go silent once the shared grain pool is full (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 21:24 UTC. `Granular::grain_share`: each sounding voice may hold an equal share of the 256 grains; `spawn` makes none for a voice holding its share (no memory asked for; a voice over its share stops adding until its grains run out). The level is normalised by the grains a voice can have, `sqrt(min(rate x size, share))`, so a capped voice isn't made quieter; an uncapped one is as before (the golden sound test is unchanged) (src/grain.rs).
- **To verify:** `grain::tests::every_note_of_a_dense_chord_gets_grains` (Density 200 Hz, Grain Size 1000 ms, three notes started a second and 0.3 s apart: each holds at least 60 grains and none more than twice another; on the old code 200, 56 and 0).

`src/grain.rs:887`: All voices share 256 grains (`MAX_GRAINS`) and `spawn` drops a grain when no slot is free. Each voice wants about rate x size grains: at Density 200 Hz and Grain Size 1000 ms the first voice holds about 200, the second about 56, the third none, so that note is silent; levels also stop matching the `sqrt(rate * size)` normalisation.

**Fix:** Cap grains per voice at `MAX_GRAINS / active voices` (or steal the oldest grain of the voice with most) and normalise by the grains actually playing. No allocation on the audio thread. Test: a three-note chord at those settings: every voice has grains and similar level.
