# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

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

### - [x] 1343. A warped zone loses its attack: the first thing heard is the sample 30 ms in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. The second grain begins half a grain before the part, so both read the part's first sound together: no read before the start is needed, and the first 60 ms are the sample's own
- **To verify:** `effect_tests::a_warped_zone_starts_with_its_attack` (three keys, against the same zone unwarped)

`src/multisamp.rs:489`: At note start both grains have place 0, but grain 1 is already half a grain old at full window weight, while grain 0, which reads the real start, has weight 0. Example: Play a drum slice as a warped zone in the Multi Sampler. At the first sample, grain 1 reads `0 + grain/2 * step` with window 1, so the transient in the first 30 ms is only heard faded in by grain 0, and the hit sounds soft.

**Fix:** In `start` (line 197) set `ga[1]` to minus half a grain times `step`, and let reads before the start hold its first frame or be silent.

### - [x] 1360. The Pedal's Overdrive type breaks up into thin, octave-up spikes on loud sounds at high Gain (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. The curve is a tanh leaning to one side with its offset taken off: it only rises, and is as uneven as before for quiet sounds. The other curves of the Pedal, and those of the other drives, only rise too
- **To verify:** `effect_tests::overdrive_keeps_a_loud_sounds_note` (three Gains: the note against its octave, and louder in never lower out)

`src/fx2.rs:200`: The curve `(v + 0.15 * v * v).tanh()` turns back upward below v = -3.3 and becomes positive below v = -6.67, while Gain can raise v to about 50, so loud negative half-waves come out positive. Example: Pedal, Type Overdrive, Gain 100 %, a sample at -0.5: v is about -25, v + 0.15*v*v is about +68, and the output is +0.7 instead of -0.7. Both halves of a loud sine sit at +0.7, and the DC blocker removes most of that. Only short spikes at the zero crossings are left.

**Fix:** Use a curve that only rises, such as a small bias inside the tanh with its offset taken off, or limit v before squaring it.

### - [x] 1361. A Duo Synth Shaped engine loses its fundamental and jumps an octave up while Shape moves from saw to square (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. The sine, triangle and square are turned to stand as the saw does (the default Shape is the saw, which is unchanged), so neighbours add up; Engine B has the same wave
- **To verify:** `effect_tests::shape_keeps_the_note_from_sine_to_square` (both engines, Shape 0 to 100 %)

`src/inst/duo.rs:126`: In `shaped`, the saw `2t-1` starts low and the square starts high, so their odd harmonics have opposite signs and cancel a third of the way across (Shape about 78 %). Sine to triangle is also a quarter cycle out of step, which dips the level. Example: Set Shape A to 78 % (or start from the default 66 % and modulate it upward with Pressure) and hold C3. The saw's fundamental at 2/3 weight and the square's at 1/3 weight are equal and opposite. All odd harmonics vanish and the note sounds as C4.

**Fix:** Line up the four waves' polarity and phase, for example by flipping the square and shifting the triangle.

### - [x] 1362. Freeze on the Tempo Echo and the Dual Reverb dulls and fades the held sound, although the reverb's help says it "holds the tail forever" (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. Frozen, the Tempo Echo goes over (in 60 ms) to a whole number of samples without Wobble, so each pass is the last one exactly, also after its time is changed; let go, it goes back. The Dual Reverb's eight lines do the same in 20 ms
- **To verify:** `effect_tests::a_frozen_echo_plays_the_same_every_time` (three Transitions, Wobble at full, a new time meanwhile, 200 passes), `effect_tests::a_frozen_reverb_keeps_its_highs` (four algorithms)

`src/fx.rs:810`: The echo writes its interpolated read back into the line on every pass. The Dual Reverb (src/fx4.rs:1028) does the same with its fractional, wobbling line lengths, and linear interpolation loses highs each time. Example: Tempo Echo with a synced time that is not a whole number of samples (or Wobble on), then Freeze on: with a half-sample fraction, 5 kHz loses about 5 % per repeat, so the loop turns muffled within a minute. In the Dual Reverb the lines are short, so the frozen tail loses several dB per second at 3-5 kHz and is dark after a few seconds.

**Fix:** While frozen, read at whole-sample positions without wobble, or replay the buffer without rewriting it.

### - [x] 1363. The Dual Reverb leans to the left and smears when Predelay is long (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. Only the reflection time is stretched on the right
- **To verify:** `effect_tests::a_long_predelay_stays_in_the_middle`

`src/fx4.rs:1021`: The right side's early reflections are read at `d * 1.07`, and `d` includes the predelay, so the predelay is stretched along with the reflection time. Example: Dual Reverb at Predelay 250 ms with a centred click: every right early reflection arrives at least 17.5 ms after its left partner, against a few milliseconds at Predelay 0. The early sound is pulled to the left.

**Fix:** Stretch only the reflection time on the right: `pre + t * sr * size * 1.07`.

### - [x] 1364. Stutter Repeat does nothing audible when Gate is no longer than Grid (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. Gate counts from the end of the caught slice, as the ring-out length did already
- **To verify:** `effect_tests::a_stutter_repeats_for_its_whole_gate` (six pairs of Grid and Gate), `fx3::tests::gate_mode_plays_the_caught_slice_then_its_repeats`

`src/fx3.rs:747`: `left` is `max(gate, slice)`, but the first pass that catches the slice uses up `left` too, so no time remains for a repeat. Longer gates also repeat one slice less than set. Example: Grid 1/4 and Gate 4 sixteenths, Chance 100 %: the catching pass takes the whole quarter note and `left` reaches 0 as it ends. The `repeating` branch never runs, so in Insert mode the sound passes through unchanged.

**Fix:** Set `left` to slice + gate, which is also what the ring-out length counts.

### - [x] 1365. Notes can keep sounding after a controller sends Reset All Controllers with the sustain pedal down (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. CC 121 also lifts the pedal in all three places, and in the Multi Sampler, which didn't take the message at all
- **To verify:** `effect_tests::reset_all_controllers_lifts_the_pedal` (every instrument: the same sound as with the pedal let up)

`src/inst.rs:355`: The CC 121 handler resets bend and modulation but not the pedal, so released notes stay held. The same gap is in src/grain.rs:1078 and src/cycleblend.rs:651. Example: Send CC 64 = 127, play a chord, send CC 121, then release the keys. The MIDI recommended practice says CC 121 lifts the pedal, but the synth still counts it as down. The chord rings until another CC 64 = 0 or a panic.

**Fix:** On CC 121 also do what pedal-up (CC 64 = 0) does: clear the pedal and release the notes it holds.

### - [x] 1366. Cycle Blend goes silent when the chosen sample has no usable cycles, even though the other sample would play (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. Each sample is asked whether it has cycles before one is chosen. A silent file is cut into (silent) cycles, so the count alone let it through: it now counts as none, for Pitch, Amp and Attack too
- **To verify:** `effect_tests::cycle_blend_plays_the_sample_that_has_cycles` (a silent and a too short file, as A and as B, all three Cycles From)

`src/cycleblend.rs:701`: The fallback `.or()` only runs when a source is missing. The `cycles() > 1` check comes afterwards and drops everything. Example: Load a silent or very short file as sample A and a good tonal sample as B, with Cycles set to A or Blend. `cyc_src` is A, the filter rejects it, and every note is silent. With A removed, B plays.

**Fix:** Filter each source by `cycles() > 1` before choosing between them, and work out `main_i` from the filtered sources.

### - [x] 1367. Turning or automating Decay, Predelay or the cuts on the Convolution Reverb clicks while it is ringing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. The block after a change is worked out with both responses and faded from one to the other, live and in a render; the old one is let go after it, on the builder thread. A longer response still has nothing of the sound from before its reach; that part comes in as sound comes in to any reverb
- **To verify:** `effect_tests::a_changed_response_makes_no_click` (Predelay and Decay up and down, both cuts, live and in a render)

`src/convo.rs:308`: `swap_in` replaces the whole response at once. The next block's output then comes from the new response with no crossfade from the old one. Example: Play a sustained pad at 100 % wet and automate Predelay from 30 to 150 ms. Each finished build shifts the whole wet signal in time at a block boundary. The waveform jumps there and a click is heard at every swap.

**Fix:** On the block after a swap, compute the output with both the old and the new partitions and fade between them.

### - [x] 1368. The Auto Filter's Comb type can lose its ringing after a short hit, and play it later under the next sound (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:14 UTC. `tail_samples` for the Comb (its line times the repeats down to -80 dB), Pitch Correct (its whole window) and the Far microphone (its bounce). Every other effect was tried, with each choice and each control at both ends: none loses anything
- **To verify:** `effect_tests::no_effect_rests_before_its_sound_is_out` (about 1,390 settings, by the engine's own rule), `effect_tests::a_late_repeat_is_heard_on_a_track` (the three, played by the engine)

`src/fx.rs:283`: `AutoFilter` has no `tail_samples`, so the engine rests it after three silent 64-frame chunks (192 samples), but the comb's first repeat can be up to 50 ms away. Two others also under-report: Pitch Correct (src/fx4.rs:1794), whose read heads reach 1,400 samples back while only its 700-sample latency is counted, and the Speaker Cabinet's Far microphone (src/fx3.rs:180) at 96 kHz and up. Example: Auto Filter, Type Comb, Frequency 50 Hz, Resonance 90 % at 48 kHz, fed a one-sample click followed by silence. The first repeat is due after 960 samples, but the effect rests after about 192, so no repeat is heard. The click stays in the line and comes out when sound next arrives.

**Fix:** Implement `tail_samples` in each; for the comb, cover its delay and ring time.
