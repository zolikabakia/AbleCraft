# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

The engine calls a device's `set_param` on the audio thread for automation and modulators, so
anything `set_param` does counts as audio-thread work.

### - [ ] 717. Drum kits that were put in stopped making their sound after an update (High)
- **The person's answer (2026-12-24):** it is the Core Trap Kit, the only kit in that session, and the whole kit is silent (not single pads). Lead for the next look: in the 2026-12-20 investigation the kit tracks of `F:\METU\1.ablecraft` exported at peak 1.0 but played live at only -28.9 dB through EQ, Grain Delay, Overdrive and Drum Bus: compare live against offline device by device on that chain (a device that behaves differently live, as #967 did for craft-libs devices, or a level/rest path that only runs live), with and without its hosted Surge XT, on a copy of the Set.
- **Investigation 2026-12-24 (separate reviewer): not reproduced as an engine bug.** On copies of the person's Sets with their real Core Library WAVs, track 3 (Core Trap Kit) renders the same live, offline, with the worker pool and on the builds of 11 December, 0.3.184 and today: kit alone -8.3 dB peak, after its own chain -22.9 dB peak / -48.9 dB RMS. The stored settings quieten it: EQ 7-Band high shelf -24 dB at 1 kHz, HMF -12 dB, Output -6.4 dB; Granular Delay at 100 % wet (no dry hits); Overdrive Tone 0. The same chain is in `Desktop\1.ablecraft` saved 11 December, and none of these four devices changed or moved onto craft-libs. The -28.9 dB lead is that same chain (bar 5); the export's peak 1.0 came from track 4 (effects off) from beat 112. Not covered: the hosted Surge XT, the person's sound card, and a session clip left stopped (track off the Arrangement until Back to Arrangement). Next: the person's try-out in `F:\METU\1.ablecraft`: play from bar 29 (track 4 loud?), switch off track 3's EQ 7-Band and Granular Delay (the kit back by 10-15 dB?), click Back to Arrangement if shown. If the sound comes back, close as not a bug (the Set's own settings).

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

### - [x] 1526. Notes on a Multi Sampler can hang after the device or its track stops running while the sustain pedal is down (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. Every instrument lets go of its keys and pedal when it stops running, as hosted ones did; the built-in ones also clear the pedal and what waits when reset
- **To verify:** `note_tests::a_pedal_down_doesnt_outlast_the_instrument_stopping`

`src/multisamp.rs:353`: `reset()` clears only the voices, not `pedal`, `pedal_held` or the queued events, and the engine calls it from `silence_stopped` when the device stops running. A pedal-up sent meanwhile never arrives, so `pedal` stays true. Example: Hold the sustain pedal, switch the Multi Sampler off, let the pedal up, then switch it on again. Every note-off is now put in `pedal_held`, so each key played rings on (a looped zone for good) until the pedal is pressed and released again.

**Fix:** Also set `pedal = false` and clear `pedal_held` and `events` in `reset()`. The instruments in src/inst.rs have the same gap: their `reset` doesn't call `ev.let_go()`.

### - [x] 1537. The Auto Filter can put out an enormous burst (thousands to trillions of times full scale) when its cutoff jumps many octaves at once (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The Clean filter's divisor is worked out from each sample's own tuning
- **To verify:** `effect_tests::a_filter_thrown_over_octaves_never_bursts`

`src/fx.rs:491`: In the Clean circuit the filter's divisor `d` is glided in a straight line from `dv(g0)` to `dv(g1)` over 16 samples while `g` glides too. In a wide jump the glided divisor is many times larger than the true 1 / (1 + g(k + g)), so the filter is unstable for those samples. Example: Low-pass, Clean, Frequency 1200 Hz (the default), LFO Shape Square, LFO Amount 100 %, on a 0.5 sine at 220 Hz. At each edge the cutoff goes between 75 Hz and 19.2 kHz. A Python port of the loop (not the Rust code itself) peaked at about 1.6e11 at 44.1 kHz and 9e4 at 48 kHz with Resonance 25. Base 5000 Hz with LFO Amount 50 % peaked at 5e6 at 48 kHz. The Random and Saw Down shapes, and an automated Frequency jump, take the same path. The existing test sweeps a sine LFO only, so it misses this.

**Fix:** Work the divisor out from the gliding `g` every sample, as `circuit_svf` does (or do so whenever g1/g0 is large), and test Square, Random and Saw LFOs at 100 % at 44.1 and 48 kHz.

### - [x] 1538. Dense grain textures pulse in level instead of sounding steady once a voice wants more grains than its share of the pool (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A grain device starts no more grains a second than its share of voices can sound one after the other
- **To verify:** `effect_tests::a_dense_chord_of_grains_is_steady`

`src/grain.rs:860`: `spawn` drops every grain past `grain_share()`, so the share is used up in one burst, then nothing starts until that burst ends, and the pattern repeats every Grain Size. Example: Grain Player or Grain Cloud, Density 200, Grain Size 1000 ms, a chord of four notes: each voice wants 200 grains and may have 64. They all start in the first 0.32 s of each second, then none do for 0.68 s. A simulation of the smooth window gives a level swinging between about 0.85 and 7.4 (some 19 dB) once a second. With two notes it swings about 6.6 dB.

**Fix:** When rate x size is over the share, lower the voice's spawn rate to share / size, so the grains it may have are spread evenly.

### - [x] 1539. With Lookahead on (the default), the Saturating Limiter clicks 3 ms before a loud hit (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. With Lookahead the gain is the mean over the lookahead, so it comes down in a ramp that ends as the peak comes out
- **To verify:** `effect_tests::a_look_ahead_limiter_comes_down_without_a_click`

`src/fx4.rs:1697`: `self.env = target` drops the gain in a single sample as soon as the peak enters the lookahead, while the delayed sound coming out is still the quiet part before it. Lookahead off has no such early step. Example: Saturation 0, Ceiling -0.3 dB, a 60 Hz bass at 0.8 with a drum hit adding 1.6 on top. In a Python port, the output steps by 0.156 between two samples 3 ms before the hit, where the bass's own largest step is 0.006. That is an audible click ahead of every loud hit.

**Fix:** Ramp the gain down across the lookahead (for example, smooth the window minimum with a moving average as long as the lookahead), so it arrives at the needed gain just as the peak does.

### - [x] 1541. Turning or automating Delay on the Stereo Widener crackles while sound plays (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A delay time turned while sound plays fades over to its new place in 10 ms (`dsp_common::Faded`, one helper for all): Stereo Widener, Time Align, Triple Filter Delay, Multi Drive, Dual Reverb, and the siblings Chorus-Ensemble and Resonators
- **To verify:** `effect_tests::a_delay_turned_while_it_sounds_doesnt_crackle`

`src/fx5.rs:397`: The delay is worked out once a block and the read jumps straight to it, with no glide or cross-fade; `Params` doesn't smooth values either. Time Align (`src/fx3.rs` line 77), the Triple Filter Delay's times (`src/fx3.rs` line 295), Multi Drive's Feedback Time (`src/fx4.rs` line 883) and the Dual Reverb's Predelay and Size (`src/fx4.rs` line 1003) do the same. Example: Stereo Widener on a held 200 Hz tone at 48 kHz, Delay dragged or automated from 0 to 20 ms: each block that brings a new value moves the right side's read by tens of samples at once. A 1 ms step is 48 samples, about a fifth of the tone's cycle, so the right side jumps and clicks at every step.

**Fix:** Cross-fade over some milliseconds from the old delay to the new one, as the Tempo Echo's Fade does. #1367 fixed the same kind of click in the Convolution Reverb.

### - [x] 1542. Stutter Repeat never repeats anything when Interval is no longer than Grid (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A line no further apart than the slice is long passes until the repeats of the slice before it are over
- **To verify:** `effect_tests::a_stutter_repeats_with_lines_as_close_as_its_grid`

`src/fx3.rs:818`: Every Interval line calls `line()`, which starts catching a new slice (`rec = 0`), so the slice is thrown away at or before the moment it is complete. #1364 fixed the same symptom for Gate, but not for Interval. Example: Interval 1/16 with Grid 1/16 (the default Grid), Chance 100 %, Mode Insert: each slice finishes exactly as the next line restarts it, so the sound passes through unchanged and the device appears to do nothing. Interval 1/32 with Grid 1/16, and 1/8 with 1/8, do the same.

**Fix:** Ignore a line while a slice is still being caught or its Gate of repeats is playing, or hold the slice to a part of the Interval.
