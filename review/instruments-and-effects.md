# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(145).md`](../ISSUES(145).md).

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

### - [x] 1787. Cycle Blend cuts samples pitched below 50 Hz or above 1 kHz into the wrong cycles, so they play out of tune or garbled (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-01 (separate reviewer), broken:** The low and high sounds named are right now (the test fails with either search taken out), but sounds with a strong resonance, mostly notes from 55 to 82 Hz, which were cut right before, are now taken for the resonance or for an octave too low. A saw at 65.4 Hz through a 1.8 kHz low-pass with Q 4 was 65.4 Hz and is now 32.7 Hz; with Q 10 it is 1822 Hz. Of 480 resonant saws tried (41 to 330 Hz, Q 0.7 to 20), 52 went from right to wrong, and samples in old Sets are analysed again. src/cycleblend.rs:271-280: the high pitch is taken whenever the middle search finds none (`mid.is_none_or`) and up to 1.5 times worse than it. Fix: take the high pitch only when the sound has no longer period that fits (look on the fine copy over the lags down to 50 Hz as well, and keep the high one only if the longer ones are whole multiples of it and fit no better), take the low one only when no period above 50 Hz fits in the longer window, settle the range once for the whole sound instead of frame by frame, and add resonant saws to the test.
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Cycle Blend looks for the pitch in three ranges: 50 to 1000 Hz as before, up to 4 kHz on a finer copy, and down to 25 Hz with a longer window, taking the outer ones only where they fit clearly better.
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: which of the three ranges it is, is settled once for the whole sound, over up to 24 places in it. High only when no longer period, down to 50 Hz, fits better; low only when none above 50 Hz fits. Everything else is analysed as before this cycle. A resonance of Q 20 within an octave or three of the note was taken for the pitch before this cycle too, and still can be
- **To verify:** `low_and_high_sounds_are_cut_into_their_cycles`; for the last fix: `cycleblend::tests::a_resonance_is_not_the_pitch` (184 resonant saws), `low_and_high_sounds_are_cut_into_their_cycles`. Not shown by a test: that the high range needs the comparison with longer periods; with that alone taken out, none of these sounds goes wrong, as the vote over the whole sound is enough for them

`src/cycleblend.rs:263`: The pitch search only covers periods from 1/1000 s to 1/50 s: a lower sound finds no pitch (or a harmonic) and falls back to 110 Hz, and a higher one is taken an octave or more too low. Example: Load a bass sample on E1 (41 Hz): its period is about 293 samples at 12 kHz, past tau_hi = 240, so most frames are unvoiced and the cycles are cut near 110 Hz. Load a 2 kHz bell: the first lag allowed is two periods, so each stored cycle holds two periods and notes sound an octave too high.

**Fix:** Widen the search to about 25 Hz - 4 kHz, with a longer window for the low end and less decimation for the high end.

### - [x] 1789. Some effects sound different at another sample rate, or when Hi-Quality is switched on, because amounts are fixed in samples (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-01 (separate reviewer), partial:** Erode's Sine mode, the Dual Reverb and the made room are alike at every rate (both tests fail with each scaling taken out), but Erode's Noise and Wide Noise still shake less at a higher rate: at Frequency 1 kHz and Amount 100 % the change measured is 0.115 at 48 kHz, 0.081 at 96 kHz (so with Hi-Quality on too) and 0.057 at 192 kHz. src/fx2.rs:668-675: the noise is made per sample, so its band holds less of it at a higher rate. Fix: multiply the band-passed noise by sqrt(sr / 48000), and run the Erode test in all three modes.
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Erode's delay, Dual Reverb's wobble and the made room's darkening are now in time rather than in samples, so they are the same at every rate; at 48 kHz nothing changed. Searched the other effects for depths counted in samples: none left.
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: Erode's noise is made louder by the square root of the rate, so its band holds as much of it: Noise and Wide Noise shake alike at every rate. At 48 kHz nothing changed
- **To verify:** `a_wobble_is_as_wide_at_every_rate`, `a_made_room_is_as_dark_at_every_rate`; for the last fix: `fx2::rate_tests::a_wobble_is_as_wide_at_every_rate`, now in all three of Erode's modes

`src/fx2.rs:657`: Erosion's wobble depth is 12 samples here; the same mistake is in the Dual Reverb's modulation (src/fx4.rs:1086, `modu * 12.0`) and in the Convolution's made room, whose darkening is a fixed amount per sample (src/convo.rs:520). Example: Erosion with Amount 100 % at 48 kHz shakes the delay over 0.5 ms; with Hi-Quality on (96 kHz inside) it is 0.25 ms, so the effect is clearly weaker. A Set at 96 kHz likewise has half the Dual Reverb wobble and a brighter made room than the same Set at 48 kHz.

**Fix:** Scale the depths by sr / 48000 (and Erosion's 64-sample buffer with them), and work out the room's smoothing from a cutoff in Hz.

### - [x] 1792. With every voice in use, a new note cuts the oldest one off dead, which can click (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-01 (separate reviewer), broken:** One to four notes taken at once fade on all 13 instruments of the test (it fails for each with the fade taken out), and no voice was left stuck at 44.1 to 192 kHz in blocks of 1, 32 and 4096. But (1) new: in the grain devices a taken voice's grains stay in the pool of 256, so with the pool full the new note's first grain finds no place and is dropped, and the note starts late: Grain Player with Grain Size 1000 ms, Density 40 and 8 notes held, the 9th starts about 31 ms late (at once before). (2) With five or more notes at once and every voice in use, the fifth and later ones still cut a voice off dead: FM steps by 20 % of its level with 5 notes, Cycle Blend by 35 %, Grain Studio by 65 %, against 0.3 % or less with 4. Fix: in `Granular::spawn` (src/grain.rs:987) take a fading voice's grain when none is free, and start no new grains for a fading voice; raise TAKEN (src/inst.rs:314) to 8 as the kit has, or better to the number of voices, and test a chord of 6 to 8 and a full pool.
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A voice taken for a new note moves to one of four extra places and fades out there in 5 ms. One routine (`Ages::take`) does it for FM, Wavetable, E-Piano, Mallet, String, the drum synths, Duo, Cycle Blend and the grain devices, whose grains and filters go with their voice.
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: 16 places for voices that fade, as many as any instrument has voices, so a chord that takes them all cuts none off. In the grain devices a fading voice begins no new grains, and with none free a new note takes the quietest grain of a fading one
- **To verify:** `a_taken_voice_fades_out` (the Snare, Hat, Clap and Cymbal share the Kick's and Tom's code; their noise can't be compared); for the last fix: `inst::voice_steal_tests::a_taken_voice_fades_out` (one note and a chord of eight), `grain::tests::a_note_begins_at_once_with_every_grain_in_use`. Not shown by a test: that a fading voice begins no new grains; with that alone taken out, the test still passes

`src/cycleblend.rs:553`: The voice taken is overwritten at once here, and the voice choice shared through `Ages::pick` (src/inst.rs:270) leaves the synths and granular instruments to do the same; the Drum Sampler Kit fades the hit it takes (#1450). Example: Cycle Blend with Release at 5 s, and a 17th note played while 16 voices still sound: the oldest voice drops from its current level to zero between two samples, heard as a click with low or sustained sounds.

**Fix:** Fade the taken voice out over a few milliseconds, as the kit does; check each instrument that uses `Ages::pick`.

### - [ ] 1800. Grain Studio's Loop mode is about 3 dB quieter than Classic at the same settings (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Checked:** 2027-01-01 09:07 UTC. Not changed: what Grain Studio's Loop level does in Sets made before needs the person's decision (the write-up says so). Left open for that.

`src/grain.rs:910`: Loop halves each grain's length, so about two overlap, but the level is still divided as for four (`rate * size`, line 1322). Example: Hold a note in Grain Studio with Grain Size 100 ms and switch Mode from Classic to Loop: the divisor stays sqrt(4) with only two grains sounding, so the level drops by about 3 dB.

**Fix:** Use the halved size in the overlap count in Loop mode. This changes the level of existing Sets, so decide whether that is wanted.

### - [x] 1801. Resetting the Saturating Limiter leaves a little of the old sound in its Color filters (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 11:58 UTC. `SatLimiter::reset` clears its four Color filters too.
- **To verify:** `effect_tests::the_limiters_color_begins_afresh`

`src/fx4.rs:1726`: `reset` clears the look-ahead and the envelope, but not the `tilt` low and high shelves. Example: Color turned away from 0 with loud bass playing, then the device is reset while the sound is loud: the first samples afterwards carry the shelves' old state, a faint thump or tick where silence is expected.

**Fix:** Reset the four `tilt` filters there too.

### - [x] 1885. Synced times from 24.1 s up to what the line holds (about 24.5 s in Tempo Echo, 26 s less spray in Grain Delay) fitted before and are now halved (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-01 11:58 UTC. The Tempo Echo's longest synced time is its line less the 4 ms of Wobble and a few samples (24.495 s), the Grain Delay's its line less the most Spray (25.495 s). The third user of `fits`, Stutter Repeat, goes by its own line's length already.
- **To verify:** `fx3::tests::long_bars_stay_on_the_beat` (7/4 at 34.5 BPM, 24.35 s, on both)

`src/fx.rs:874`: Example: A Set in 7/4 at 34.5 BPM with Tempo Echo on 2 Bars (24.35 s) played its repeat on time before and now plays it after 12.2 s. Found by reading, not run.

**Fix:** Make the limit the line's own length less the wobble or spray.
