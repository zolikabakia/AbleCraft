# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(200).md`](../ISSUES(200).md).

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

### - [x] 1601. A ringing drum hit is cut dead with a click when Decay is turned or automated down (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. A hit ends 50 ms after its body has died away by 70 dB, which with Decay left alone is when it ended before. All six drum synths.
- **To verify:** `effect_tests::a_ringing_hit_is_not_cut_by_a_turned_decay`

`src/inst.rs:1382`: In `DrumSynth::process` a voice ends once its age passes `dec * 8.0 + 0.05`, using the Decay of now, however loud its envelope still is. Example: Cymbal Synth, Decay 4000 ms, one hit; 1 s later Decay is automated to 100 ms. The limit becomes 0.85 s, so the voice is switched off at once while its envelope is still about 0.78: a step to silence.

**Fix:** End the voice when its envelope (and the clap's bursts) has died away, not by its age against the current Decay.

### - [x] 1602. The Auto Filter's Comb type can crackle or sound gritty while its frequency moves (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. The Comb's read glides to its new place across each stretch, at most two samples a sample; where the frequency stands still it is the same as before.
- **To verify:** `effect_tests::a_moving_comb_does_not_crackle` (swept, and turned both ways)

`src/fx.rs:629`: The comb works out its delay `d` once per 16-sample stretch and jumps the read place to it, while the other types glide and the delay devices fade (#1537, #1541). Example: Type Comb, Resonance 80 %, LFO Amount 50 % (or Frequency automated) on a bright sound: the read place steps every 16 samples, adding a buzz near 3 kHz at 48 kHz. A large knob move is a click that then repeats in the feedback.

**Fix:** Glide `d` across the stretch from the last one's value, or fade between the two places with `Faded`.

### - [x] 1604. The Bus Compressor holds the sound down after a pause, however long the pause was (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. An effect isn't rested before its Release is over (`engine::releases`, `dsp_common::fallen`: till it has fallen by 70 dB). Every effect was tried with each control at both ends, a quiet part after a loud one and five silent seconds: the Compressor, Gate, Maximizer, Saturating Limiter, Auto Wah and Tube Drive had it too, and the Auto Filter's envelope and the Drum Bus's Comp, which have waits of their own beside the Bus Compressor's, Three-Band Dynamics', Transient Shaper's and Band Shaper's. What still differs after a pause in others is their echo or where their LFO is.
- **To verify:** `effect_tests::a_pause_lets_go_of_what_came_before` (each on a track, played by the engine)

`src/fx3.rs:517`: It gives no `tail_samples`, so the engine rests it after three silent blocks (about 4 ms) and its release stands still until sound returns; Three-Band Dynamics, Transient Shaper and Band Shaper keep their followers the same way. Example: Bus Compressor on Auto release, a loud part held down by 12 dB, then 5 s of digital silence and a quiet part: the quiet part starts about 8 to 12 dB too low and swells up over a second, though the release should have ended during the pause.

**Fix:** Give each a tail as long as its release, or let the followers fall by the time that passed while it rested.

### - [x] 1605. Tempo Echo's Repitch glide never reaches a long delay time, and Freeze then dulls the sound (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. The echo's read is counted in f64, so its glide arrives.
- **To verify:** `effect_tests::a_repitched_echo_reaches_a_long_time`

`src/fx.rs:922`: `cur` is an f32, and once 0.0005 of what is left is under half its smallest step it stops moving: 8 samples short at 2 s and 48 kHz, 16 at 4 s. Freeze counts more than 4 samples as still gliding, so it never goes over to its still, whole-sample read (#1362). Example: 48 kHz, Transition Repitch, the time turned from 500 ms to 2 s, then Freeze: the read stays 7.8125 samples short, between two samples and still moved by Wobble, so the frozen loop loses its highs with each pass.

**Fix:** Keep `cur` in f64, or go straight to the target once it is a few samples away.

### - [x] 1696. Spectral Blur can play old sound when its Low Freq or High Freq is opened up again (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. The averages outside the range follow the sound like those inside.
- **To verify:** `effect_tests::a_reopened_blur_has_forgotten_the_old_sound`

`src/fx4.rs:1399`: Bins outside the range are skipped, so their average `avg` stays as loud as it was when the range left them. Example: Blur 100 %, Low Freq automated from 20 Hz to 500 Hz during a loud bass part and back to 20 Hz in a quiet part: the old bass comes back at its former level and takes about a second to fade.

**Fix:** Let the averages outside the range go on falling (or following the sound) while they are not heard.

### - [x] 1697. Pump clicks at the start of each step on a held sound (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Pump's level comes down over 2 ms from the step's start, in a soft curve. Golden sounds recorded again.
- **To verify:** `effect_tests::pump_comes_down_without_a_tick`, `golden::every_device_sounds_as_recorded`

`src/fx5.rs:337`: The gain drops from full to `1 - Depth` between one sample and the next; the code leaves out the glide there on purpose. Example: Pump at its default Depth of 80 % on a sustained bass or pad: at each step the gain jumps from 1.0 to 0.2 in one sample, a tick in time with the song.

**Fix:** Take the level down over a millisecond or two.

### - [x] 1698. Stutter Repeat sounds gritty when Pitch is turned down (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. The slice is read between its samples, its last one going over into its first, and the place is counted in f64. Without Pitch it is the slice itself. The moved setting's golden sound recorded again.
- **To verify:** `effect_tests::a_stutter_pitched_down_is_clean`, `golden::every_device_sounds_as_recorded`

`src/fx3.rs:850`: The repeats read the caught slice at `pos as usize`, whole samples only, while the other players read between two samples. Example: Pitch -12 on a clean tone or a cymbal: every sample is played twice, which adds harsh, out-of-tune highs that a lower pitch should not have. It is worse at -24 and -48.

**Fix:** Read between the sample and the next one, wrapping at the slice's end.

### - [x] 1700. A fast sweep of the Auto Filter's Morph type can sound stepped (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Morph glides its tuning as the ordinary types do (one piece of code for both), the Auto Wah across its 16 samples. The Auto Wah's golden sounds recorded again. No other effect holds a filter's tuning that way.
- **To verify:** `effect_tests::a_swept_morph_and_wah_are_not_stepped`, `golden::every_device_sounds_as_recorded`

`src/fx.rs:491`: Its tuning `g` is worked out once per 16 samples and held, while the ordinary types glide it sample by sample so there are 'no steps while it sweeps'; the Auto Wah holds its tuning the same way (src/fx5.rs:255). Example: Type Morph with high Resonance, LFO Amount 100 % at 20 Hz on a low, pure tone: the cutoff moves in steps 3,000 times a second, a faint buzz that the Low-Pass type doesn't have.

**Fix:** Glide `g` across the stretch in both.

### - [x] 1701. High notes on Mallet Physics can tick as their pitch bends (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Each partial fades between 0.40 and 0.45 of the sample rate (`inst::near_top`, which the Electric Piano's bell uses too now).
- **To verify:** `effect_tests::a_partial_fades_at_the_top_of_the_band`

`src/inst.rs:885`: `mal_tune` switches a partial off or on at once as it crosses 0.45 of the sample rate, whatever its level is then. Example: Material 0 (wood), Brightness 100 %, a note near 1.2 kHz at 48 kHz with the mod wheel up: its fourth partial (17.6 times the note) goes in and out with the vibrato, a small step each time.

**Fix:** Fade each partial out as it nears the limit, as the Electric Piano's bell does.

### - [x] 1703. The later part of a long impulse response is resampled roughly (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. The place in the file is counted in f64.
- **To verify:** `convo::builder_panic_tests::a_long_response_is_read_cleanly_to_its_end`

`src/convo.rs:433`: The read position is `i as f32 * ratio`, whose fraction shrinks to 1/32 or 1/16 of a sample hundreds of thousands of samples in, as #831 was for delay lines. Example: A 44.1 kHz response 8 s long in a 48 kHz Set: past 262,144 source samples (about 6 s) positions are rounded to 1/32 of a sample, which adds noise to the tail. It is coarser for longer responses at higher rates.

**Fix:** Count the position in f64 and convert only the fraction.

### - [x] 1704. The Duo Synth's `reset` leaves the sustain pedal, the notes it holds and the queued notes as they were, while the instruments in src/inst.rs call `ev.let_go()` there (#1526) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Both resets let go of the pedal, what it holds and what waits. Every other instrument was tried the same way and does already.
- **To verify:** `effect_tests::a_reset_lets_the_pedal_up` (every instrument)

`src/inst/duo.rs:296`: `CycleBlend::reset` (src/cycleblend.rs:608) has the same gap. The engine lets go of the notes first when a device stops, but not when it resets one after a bad sample or a fault. Example: The pedal is down when a Duo Synth faults, and it is then retried, which calls only `reset`. If the pedal came up in between, the synth still thinks it is down and later notes hang.

**Fix:** Let go of the events and the pedal in both resets.

### - [x] 1705. Turning the grain Position to 100 % plays the start of the sample instead of its end (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. At exactly 100 %, with nothing scanned, grains begin their own length before the end: holding them just inside it, as the fix below has it, would have come round to the start after one sample, which is what was wrong. Every other position plays as before. Grain Player, Cloud, Stream and Studio.
- **To verify:** `effect_tests::grains_at_the_end_play_the_end`

`src/grain.rs:912`: The place is wrapped with `rem_euclid(rl)`, so exactly the region's end becomes its start. Example: Grain Player, Position 100 %, Spray 0, Scan 0: every grain begins at Sample Start, while at 99.9 % they begin at the end.

**Fix:** Hold an unscanned position just inside the region's end before wrapping.

### - [x] 1706. Some effects move at a different speed at another sample rate (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. All three are worked out from the sample rate, the same as before at 48 kHz.
- **To verify:** `effect_tests::a_repitched_echo_reaches_a_long_time` (the glide at 96 kHz), `effect_tests::clicks_and_blur_last_as_long_at_every_rate`

`src/fx.rs:922`: Tempo Echo's Repitch glide goes a fixed 0.0005 of the way each sample; Vinyl's click smoothing (src/fx2.rs:754) and Spectral Blur's averaging per hop (src/fx4.rs:1380) are fixed the same way. Example: The same Set at 96 kHz: a Repitch time change glides in half the time and bends the repeats' pitch about twice as far as at 48 kHz.

**Fix:** Work these out from the sample rate, keeping today's values at 48 kHz.

### - [x] 1707. High notes on the Duo Synth's Harmonic engine can tick as their pitch bends (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Each partial, and its part in the level, fades out with `inst::near_top`.
- **To verify:** `effect_tests::a_partial_fades_at_the_top_of_the_band`

`src/inst/duo.rs:228`: A partial is dropped at once when it passes 0.45 of the sample rate, and the level correction changes with it, so the wave steps. Example: Harmonic engine, Shape 100 %, a note near 2.7 kHz at 48 kHz with vibrato: the eighth partial goes in and out several times a second, each time a step in the wave.

**Fix:** Fade each partial out as it nears the limit, as the Electric Piano's bell does.
