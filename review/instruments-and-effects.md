# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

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

### - [x] 655. All Sound Off doesn't silence the granular instruments; their release keeps spawning grains (#251's fix doesn't go far enough) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 4, instruments and effects)
- **Fixed:** 2026-12-20 16:08 UTC, on top of commit `185a23be`. The granular instruments' `reset` (All Sound Off, CC 120) also ends every voice (`on` false, both envelopes back at rest), so no voice is left in its release to spawn grains; All Notes Off (CC 123) still releases as before.
- **To verify:** `grain::tests::all_sound_off_silences_the_grains_at_once`: a Grain Cloud with a 2.5 s release playing a note, then CC 120: the next blocks are silent and no voice is on. The builder saw it fail with the voices left on (grains kept sounding).
- **Re-checked:** 2026-12-20 10:55 UTC, still present (`src/grain.rs:968`) (medium review of part 4, commit `156ab2cb`)

`src/grain.rs:968`: `midi` routes CC 120 to `reset()`, which only calls `all_notes_off()`; the voices stay `on`, so new grains keep spawning while the release (up to 10 s on Player/Cloud, 20 s on Studio) plays out, against the comment at line 1035 ('silent at once'). Example: Grain Cloud with Release 2500 ms plays a chord and the panic button sends CC 120; grains keep coming for about 2.5 s.

**Fix:** In `reset()`, also set every voice's `on = false` and zero its envelopes, as the other instruments do.

### - [x] 656. Loading an impulse response into an existing Convolution Reverb rebuilds it under the engine lock, so the audio drops out (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 4, instruments and effects)
- **Fixed:** 2026-12-20 16:28 UTC, on top of commit 72cac1d2. While sound plays, set_sample no longer builds the response where it is handed over (under the engine lock): it marks the file stale and the builder thread builds it, as for a control; a build already asked for (the old file) is thrown away when it comes
- **To verify:** convo::tests::a_file_loaded_while_playing_builds_off_the_lock (fails with set_sample building at once: the hand-over asks for memory); convo::tests::a_late_response_for_the_old_file_is_thrown_away
- **Re-checked:** 2026-12-20 10:55 UTC, still present (`src/convo.rs:515`) (medium review of part 4, commit `156ab2cb`)

`src/convo.rs:515`: `set_sample` always calls `rebuild()` (resampling, filtering and FFTs of up to 938 partitions per side, then freeing the old lanes), and `engine::sync_devices_from` calls `set_sample` inside `rt.sync_with`, under the lock. Example: during playback a 10 s IR is dropped on a reverb already on a track; the audio callback waits tens of milliseconds and the output drops out.

**Fix:** In `set_sample`, hand the build to the builder thread when `started && !offline`, as `response_changed` does, or build it in `prepare_devices` outside the lock (as #49 did for Cycle Blend).

### - [x] 657. The Convolution Reverb and Time Align go to sleep before their delayed sound comes out (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 4, instruments and effects)
- **Fixed:** 2026-12-20 16:21 UTC, on top of commit `cf8ca544`. The Convolution Reverb, Time Align and Stutter Repeat report a `tail_samples`, so `engine::rest_after` waits for their delayed sound before resting them: the reverb one block plus its whole response (its predelay is in it), Time Align the longer side's delay, Stutter Repeat one Grid's recording plus one Gate's repeats at the tempo.
- **To verify:** `convo::tests::the_reverb_says_how_long_its_sound_lasts` (200 ms predelay and a 1 s decay: the tail reaches past the wet sound's end) and `fx3::tail_tests::delays_say_how_long_their_sound_lasts` (Time Align at 100 ms on either side, Stutter Repeat at 120 BPM). The builder saw each fail with its tail at none.
- **Re-checked:** 2026-12-20 10:55 UTC, still present (`src/convo.rs:485`, `src/fx3.rs:59`); it reaches further: Stutter Repeat (`src/fx3.rs:728`) has no tail either, so its repeats can be cut while the input is silent (medium review of part 4, commit `156ab2cb`)

`src/convo.rs:485`: The Convolver's wet output is delayed by at least one 1024-sample block plus Predelay (up to 200 ms), and Time Align (src/fx3.rs:59) by up to 100 ms, but neither reports `tail_samples` or `latency`, so `engine::rest_after` rests them after 3 silent blocks (768 samples). Example: Predelay 200 ms and a 5 ms gated snare hit followed by silence; the device is skipped before the wet hit, due 9600 samples later, is played.

**Fix:** Give both a `tail_samples()`: block + predelay + response length for the Convolver, the current delay for Time Align.

### - [x] 658. A burst of note-ons can overload one String Physics block (#397 again, in another instrument) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 4, instruments and effects)
- **Fixed:** 2026-12-20 18:22 UTC, on top of commit 20ba8bfe. A String Physics note-on writes only its pluck: it no longer clears the whole 16,384-sample string; the samples an earlier note left there read as silence (str_read, below clean_from and ahead of the write head) until the loop has gone round once
- **To verify:** inst::tests::a_string_note_on_writes_only_its_pluck (counts samples written: 1,748,464 for 100 low note-ons with the full clear, at most 100 plucks now; and a string full of old samples plays a note, bent down too, exactly as a cleared one)
- **Re-checked:** 2026-12-20 10:55 UTC, still present (`src/inst.rs:1019`) (medium review of part 4, commit `156ab2cb`)

`src/inst.rs:1018`: Every note-on zeroes the whole 16,384-sample string buffer and then writes up to about 16k noise samples twice with `%` indexing, even when it only steals one of 12 voices; up to 512 note-ons are queued per block. Example: a MIDI flood sends hundreds of low note-ons in one block: 512 x (16,384 + 2 x ~5,800) is about 14 million writes in one 256-frame callback, and the audio drops out.

**Fix:** Clear and fill only the `n + 1` samples the loop reads, or fill lazily as the Duo's `ks_lo` does.

### - [x] 659. Stutter Repeat skips the boundary playback starts on, so its first repeat comes one Interval late (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 4, instruments and effects)
- **Fixed:** 2026-12-20 18:29 UTC, on top of commit 66de18bb. Stutter Repeat counts the first Interval line when playback starts on it (within one sample); started between two lines it still waits for the next. The golden sound of Stutter Repeat (beat_repeat, beat_repeat@moved) re-recorded: its render starts on a line, so it now repeats from there
- **To verify:** fx3::tests::a_stutter_starts_on_the_line_playback_starts_on (fails without the fix: nothing repeats from beat 1); golden::every_device_sounds_as_recorded with the re-recorded beat_repeat entries

`src/fx3.rs:785`: `set_transport` sets `cycle = i64::MIN` while stopped; on the first sample `cyc != self.cycle` is true but the `self.cycle != i64::MIN` guard stops the capture. Example: Interval 4 Bars, Chance 100 %, playback from bar 1: nothing repeats until bar 5.

**Fix:** Also trigger when `cycle == MIN` and `q` is on a boundary, e.g. `(q - offset) % interval < beats_per_sample`.

### - [x] 714. Stop doesn't silence a One-Shot Sampler hit still in its attack (#242's fix doesn't cover the attack) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 16:13 UTC, on top of commit `a06f5aeb`. A One-Shot Sampler voice that is stopping no longer rises in its attack (`rising` is cleared), so the stop's fade only falls and the hit ends; nothing else in the envelope changes.
- **To verify:** `drumsamp::tests::stop_in_the_attack_fades_the_hit_out`: a hit with a 200 ms attack stopped 10 ms in is silent within about 80 ms. The builder saw it fail with the attack still rising (it held at about -50 dB).

`src/drumsamp.rs:193`: While `rising` is set, each sample adds `att` and then multiplies by `stop_k` (about 0.982), so the level settles at att*k/(1-k) instead of falling; for any attack over about 1.1 ms that is under 1.0, so `rising` never ends and `amp < 1e-4` is never reached. Example: Attack 5 ms, Stop pressed within 5 ms of a hit: the voice holds at about -13 dB until the sample ends (seconds for a long sample); with a 200 ms attack, about -45 dB.

**Fix:** When `stopping` is set, clear `rising` (or skip the attack step) so the fade only falls.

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
