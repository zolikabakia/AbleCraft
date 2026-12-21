# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(90).md`](../ISSUES(90).md).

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

### - [x] 771. A looped zone with a short loop, played well above its root, stops looping and holds one sample value (a DC level) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:05 UTC, commit `1e79adff` (Cycle 3 medium review, part 3)
- **Fixed:** 2026-12-21 05:05 UTC, A looped zone whose playback step is longer than its loop wraps back into the loop with a modulo (after the usual single subtraction, so ordinary loops play exactly as before)
- **To verify:** multisamp::tests::a_short_loop_played_high_keeps_looping (an 8-frame looped part played 47 semitones up through MultiSampler::process: fails without the fix, one value held)

`src/multisamp.rs:413`: At the loop end the code subtracts the loop length once per output sample (`v.pos -= len - ls`); when `step` is larger than the loop length, `pos` grows every sample and `read` clamps it to the end of the part. An 8-frame single-cycle loop (common in chiptune SoundFonts) played 4 octaves up at 44.1k to 48k (step about 14.7) plays a constant offset instead of the tone.

**Fix:** Wrap with a modulo, e.g. `v.pos = ls + (v.pos - ls).rem_euclid(len - ls)`, or loop the subtraction while `pos >= len`. Test: an 8-frame loop played with a step of 15 keeps reading inside the loop.

### - [x] 774. With an attack source chosen, Cycle Blend notes dip in level and click right after the attack sample ends (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:20 UTC, commit `ecb65b72` (Cycle 3 medium review, part 4)
- **Fixed:** 2026-12-21 05:10 UTC, Cycle Blend's attack crossfade runs in real time (samples since the note began, not the Speed-scaled curve clock) and is over by the time the attack sample runs out at its playback rate, so the note never fades from silence after it; the golden data was re-recorded for cycle_blend and cycle_blend@moved (their first 60 ms no longer dip)
- **To verify:** cycleblend::tests::no_dip_after_the_attack_sample_ends (plays a note with Attack From A and a 60 ms fade through CycleBlend::process, at Speed 100 % and 10 %: fails without the fix, the level falls to about half after the attack)

`src/cycleblend.rs:678`: The attack sample is only about 25-50 ms (`attack_end` + 20 ms, read faster on notes above the source's median), but the crossfade runs for the whole `attack_len` (60 ms by default, up to 500 ms), timed by `v.t`, which also moves with Speed. Once `pos + 1 >= a.attack.len()`, `atk` is 0 while the fade still applies `y = 0*(1-x) + y*x`. A clean tone with Attack From = A and a 60 ms fade: the attack plays 31 ms, then the output falls at once to about half the cycle level and ramps back by 60 ms, a click and dip on every note (longer at Speed 10 % or with a longer fade).

**Fix:** End the crossfade when the attack sample runs out (cap the fade at the attack's length at its playback rate), or keep the last weight once the attack is used up, and time the fade in real time rather than `v.t`. Test: a note's level has no dip after the attack sample ends.

### - [x] 775. Electric Piano high notes give an out-of-tune aliased bell tone: the 13.9x bell partial is never checked against Nyquist (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:20 UTC, commit `ecb65b72` (Cycle 3 medium review, part 4)
- **Fixed:** 2026-12-21 05:14 UTC, The Electric Piano's bell partial (13.9 times the note) fades out between 0.40 and 0.45 of the sample rate and is left out above, so high notes no longer fold it back as an out-of-tune tone; below 0.40 its gain is exactly 1 (golden renders unchanged)
- **To verify:** inst::ep_bell_tests::a_high_notes_bell_does_not_fold_back (plays a C7 at 48 kHz through EPiano::process and measures 18.9 kHz: fails without the fix, the folded bell at half the note's level)

`src/inst.rs:767`: The bell partial runs at 13.9 times the note (`x.pb = fr(x.pb + inc * 13.9)`) with no Nyquist check, unlike Mallet Physics' `live[k]`. At 48 kHz with the default Tine (40 %), any note above about A6 puts it above 24 kHz: C7 (2093 Hz) gives a 29.1 kHz partial that folds back to about 18.9 kHz for the first 0.25 s of every note.

**Fix:** Drop or fade out the bell partial when `f * 13.9` reaches `sr * 0.45`, as `mal_tune` does. Test: a C7 at 48 kHz has no energy near 18.9 kHz from the bell.

### - [x] 776. Wavetable Synth and Cycle Blend upper notes alias: their tables are played at every pitch with no band-limiting (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:20 UTC, commit `ecb65b72` (Cycle 3 medium review, part 4)
- **Fixed:** 2026-12-21 05:24 UTC, The Wavetable Synth keeps each table band-limited at 11 harmonic counts (made once) and a note plays the fullest band whose top harmonic stays under half the sample rate - the whole table, as before, for every note up to about B4 at 48 kHz; Cycle Blend keeps each cycle's top harmonic and band-limited copies of its cycles (128 down to 1 harmonic) and plays the cycles as they are while their harmonics fit, else the fullest copy that does. Low and middle notes are unchanged: every golden render is bit-identical
- **To verify:** inst::wt_band_tests::a_saw_c6_has_no_folded_harmonics and cycleblend::tests::cycles_played_high_have_no_folded_harmonics (play a C6 through WavetableSynth::process and CycleBlend::process and measure where harmonics 40 and 44 fold to: both fail without the fix)

`src/inst.rs:659`: Every Wavetable table holds up to 48 harmonics at full strength and `table_read` plays the same table at every pitch (no mip levels, no harmonic cut by note); Cycle Blend's `shape()` (src/cycleblend.rs:444) does the same with its 512-sample cycles. The saw table at C6 (1046 Hz) at 48 kHz folds harmonics 23 to 48 (24-50 kHz) back across the audible band; Cycle Blend cycles taken from a 110 Hz sample played at C6 likewise.

**Fix:** Keep band-limited copies of each table (one per octave, harmonics cut to Nyquist / f0) and pick by note; band-limit or choose by pitch for Cycle Blend's cycles too. This changes the sound of high notes: check against the golden renders. Test: a saw-table C6 has no energy at the folded harmonic frequencies.
