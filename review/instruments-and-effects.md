# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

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

### - [x] 1786. In Grain Cloud, reversed grains at Position 0 % play the end of the sample instead of its start (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A grain's place is worked out after its direction is known: one played backwards with no room before it begins one grain further in, and at 100 % only a forward grain is moved back from the end. Grain Cloud's golden sounds were recorded again (`grain_cloud`, `grain_cloud@moved`).
- **To verify:** `reversed_grains_stay_where_position_is`

`src/grain.rs:920`: A reversed grain reads backwards from Position, so at the region's start it wraps straight round to the region's end; the Position 100 % correction (#1705, line 884) also moves reversed grains, which should start at the very end. Example: Grain Cloud with Position 0 %, Spray 0, Scan 0 and Reverse 100 %, on a sample with a loud attack and a different ending: pos = rs and step < 0, so the next read is rem_euclid-wrapped to just before re, and every grain sounds the sample's ending.

**Fix:** Choose the direction before the position, start a reversed grain one grain's read length further in when there is no room before it, and apply the 100 % shift to forward grains only.

### - [x] 1787. Cycle Blend cuts samples pitched below 50 Hz or above 1 kHz into the wrong cycles, so they play out of tune or garbled (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Cycle Blend looks for the pitch in three ranges: 50 to 1000 Hz as before, up to 4 kHz on a finer copy, and down to 25 Hz with a longer window, taking the outer ones only where they fit clearly better.
- **To verify:** `low_and_high_sounds_are_cut_into_their_cycles`

`src/cycleblend.rs:263`: The pitch search only covers periods from 1/1000 s to 1/50 s: a lower sound finds no pitch (or a harmonic) and falls back to 110 Hz, and a higher one is taken an octave or more too low. Example: Load a bass sample on E1 (41 Hz): its period is about 293 samples at 12 kHz, past tau_hi = 240, so most frames are unvoiced and the cycles are cut near 110 Hz. Load a 2 kHz bell: the first lag allowed is two periods, so each stored cycle holds two periods and notes sound an octave too high.

**Fix:** Widen the search to about 25 Hz - 4 kHz, with a longer window for the low end and less decimation for the high end.

### - [x] 1788. Turning up Grain Delay's Frequency from a low value can leave a hole in the delayed sound for up to about a second (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. When Frequency rises, the wait for the next grain is cut to the new distance; Reset clears it. (Tried out: there was no gap, as the old long grains went on, but the new ones came up to a second late.)
- **To verify:** `grains_come_at_once_when_frequency_rises`

`src/fx3.rs:391`: The countdown to the next grain (`next`) was set from the old, slow rate and is not shortened when the rate rises; `reset` does not clear it either. Example: Frequency at 1 Hz, then automated to 150 Hz just after a grain has started: `next` is still about 48,000 samples, so no short grain starts for nearly a second. The wet sound is only the old long grain fading out, then the dense grains begin suddenly.

**Fix:** Limit it each block with `self.next = self.next.min(every)`, and set it to 0 in `reset`.

### - [x] 1789. Some effects sound different at another sample rate, or when Hi-Quality is switched on, because amounts are fixed in samples (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Erode's delay, Dual Reverb's wobble and the made room's darkening are now in time rather than in samples, so they are the same at every rate; at 48 kHz nothing changed. Searched the other effects for depths counted in samples: none left.
- **To verify:** `a_wobble_is_as_wide_at_every_rate`, `a_made_room_is_as_dark_at_every_rate`

`src/fx2.rs:657`: Erosion's wobble depth is 12 samples here; the same mistake is in the Dual Reverb's modulation (src/fx4.rs:1086, `modu * 12.0`) and in the Convolution's made room, whose darkening is a fixed amount per sample (src/convo.rs:520). Example: Erosion with Amount 100 % at 48 kHz shakes the delay over 0.5 ms; with Hi-Quality on (96 kHz inside) it is 0.25 ms, so the effect is clearly weaker. A Set at 96 kHz likewise has half the Dual Reverb wobble and a brighter made room than the same Set at 48 kHz.

**Fix:** Scale the depths by sr / 48000 (and Erosion's 64-sample buffer with them), and work out the room's smoothing from a cutoff in Hz.

### - [x] 1790. Switching the Auto Filter back to its Comb type plays a moment of old sound (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A filter type starts empty when it is chosen; among Low-pass to Morph, which share their state, the sound goes on as before.
- **To verify:** `a_filter_type_begins_empty`

`src/fx.rs:646`: The comb's delay line, and the held value of the Resampling type, keep what they held when another Type was chosen, and nothing clears them on the way back. Example: Play a loud chord through Comb at high Resonance, switch Type to Low-pass for some bars, stop the input, then switch back to Comb: the stale line is read and fed back, so the old chord rings out of silence.

**Fix:** Remember the last Type, and clear the comb line, its glide, `hold` and the other types' filter states when it changes.

### - [x] 1791. With At the End on Loop, a held Cycle Blend note can click each time its curves come round (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. The last 40 ms of a looped Cycle Blend note fade into its start, in pitch, level and wave.
- **To verify:** `a_looped_note_comes_round_without_a_click`

`src/cycleblend.rs:740`: Time jumps from the last cycle to the first at whatever point the wave is at, so the wave shape and the loudness from the amp curve both change within a sample or a few. Example: Load a decaying pluck as A with Amp From A and At the End = Loop, and hold a note: at the loop point the level goes from nearly 0 to the loudest cycle in the middle of a wave, giving a click on every pass.

**Fix:** Crossfade the last stretch into the start over a few cycles, or at least jump at a cycle boundary and smooth `amp` across it.

### - [x] 1792. With every voice in use, a new note cuts the oldest one off dead, which can click (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A voice taken for a new note moves to one of four extra places and fades out there in 5 ms. One routine (`Ages::take`) does it for FM, Wavetable, E-Piano, Mallet, String, the drum synths, Duo, Cycle Blend and the grain devices, whose grains and filters go with their voice.
- **To verify:** `a_taken_voice_fades_out` (the Snare, Hat, Clap and Cymbal share the Kick's and Tom's code; their noise can't be compared)

`src/cycleblend.rs:553`: The voice taken is overwritten at once here, and the voice choice shared through `Ages::pick` (src/inst.rs:270) leaves the synths and granular instruments to do the same; the Drum Sampler Kit fades the hit it takes (#1450). Example: Cycle Blend with Release at 5 s, and a 17th note played while 16 voices still sound: the oldest voice drops from its current level to zero between two samples, heard as a click with low or sustained sounds.

**Fix:** Fade the taken voice out over a few milliseconds, as the kit does; check each instrument that uses `Ages::pick`.

### - [x] 1793. Key pressure (polyphonic aftertouch) from a keyboard does nothing on the granular instruments (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Polyphonic key pressure moves its own note's pressure in the grain devices, and Reset All Controllers clears it.
- **To verify:** `key_pressure_moves_its_own_note`

`src/grain.rs:1104`: Their `midi` takes only channel pressure (0xD0), while the app passes key pressure (0xA0) on to instruments and the synths in src/inst.rs (line 350) use it. Example: Grain Studio with Pressure routed to Cutoff, played from a keyboard that sends polyphonic aftertouch: pressing harder sends 0xA0 messages, which fall into the `_ => {}` arm, so the cutoff never moves. The same keyboard deepens the vibrato on the FM Synth.

**Fix:** Take 0xA0 too, with the value from msg[2], ideally for the voice playing that key in Grain Studio.

### - [x] 1794. At high sample rates the Frequency Shifter no longer shifts bass cleanly: a second copy, shifted the other way, is heard with it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. The Frequency Shifter's quarter turn is worked out for the running rate and is good from 20 Hz. Found with it: the one-sample wait stood on the wrong side, so at 48 kHz the unwanted copy was only about 1 dB below the wanted one at 5 kHz; that is put right too. The golden sounds `freq_shifter` and `freq_shifter@moved` were recorded again.
- **To verify:** `the_frequency_shifter_shifts_one_way`

`src/fx5.rs:106`: Its all-pass coefficients are fixed numbers made for 44.1/48 kHz, so the range where the two chains stay a quarter-turn apart moves up with the rate. Example: A Set at 192 kHz, or at 96 kHz with Hi-Quality on, shifting a 41 Hz bass note: worked out from these coefficients, the unwanted copy is only about 16 dB below the wanted one (11 dB at 30 Hz), against about 47 dB at 48 kHz. The bass beats and sounds muddy.

**Fix:** Work the coefficients out for the running rate, or add sections for the higher rates so the range still reaches down to about 20 Hz.

### - [x] 1795. High notes on the FM Synth can carry harsh, out-of-tune tones (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. The FM amount is held to what the note's pitch leaves room for under half the sample rate; notes that had room sound as before.
- **To verify:** `high_fm_notes_fold_nothing_back`

`src/inst.rs:493`: The modulator runs at up to 16 times the note with no check against half the sample rate, so it and its sidebands fold back; the Electric Piano's bell (#775) and the Wavetable Synth (#776) were corrected for this, but not this one. Example: Mod Ratio 16 and Mod Amount 3 at 48 kHz, playing C7 (2093 Hz): the modulator is at 33.5 kHz, above the 24 kHz limit, so it acts as 14.5 kHz and puts sidebands at frequencies unrelated to the note.

**Fix:** Fade the modulation amount out as the modulator and its main sidebands near the top of the band (`near_top` does this for the bell), or run the voice oversampled.

### - [x] 1796. An impulse response recorded at a higher sample rate than the Set can sound harsher than the file (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A response recorded at a higher rate is low-passed before it is stepped down.
- **To verify:** `a_response_at_a_higher_rate_folds_nothing_back`

`src/convo.rs:434`: It is brought down to the running rate by reading between neighbouring samples only, with no low-pass first, so everything above half the new rate folds back into the audible range; High Cut is applied afterwards and cannot separate it. Example: Load a 96 kHz room response into a 48 kHz Set: every second sample is taken, so the response's content at 30 kHz lands at 18 kHz and that at 42 kHz at 6 kHz, which stays audible even with High Cut at its default 9 kHz.

**Fix:** Low-pass the response below half the running rate before stepping through it whenever `ratio` is above 1, or use a proper resampler (this runs off the audio thread while sound plays).

### - [x] 1797. In long bars at a slow tempo, bar-synced times are cut short and fall out of time (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A synced time longer than the effect can hold is halved until it fits, so it stays on the beat: Tempo Echo, Grain Delay and Stutter Repeat.
- **To verify:** `long_bars_stay_on_the_beat`

`src/fx.rs:868`: The Tempo Echo's line holds 24.5 s, enough for 8 beats at 20 BPM, but "2 Bars" now follows the Set's own bar length and can be longer; Granular Delay (src/fx3.rs:366, 26 s) and Stutter Repeat's "1 Bar" grid (src/fx3.rs:763, 12.2 s) have the same limit. Example: A Set in 7/4 at 30 BPM with Tempo Echo's Time on 2 Bars: 14 beats are 28 s, `target` is clamped to about 24.5 s, and every repeat comes 3.5 s early. In the same Set, Stutter Repeat with Grid 1 Bar needs 14 s and catches only 12.2 s.

**Fix:** Size the lines for the longest bar supported, or halve a synced time that does not fit so it stays on the beat.

### - [ ] 1800. Grain Studio's Loop mode is about 3 dB quieter than Classic at the same settings (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Checked:** 2027-01-01 09:07 UTC. Not changed: what Grain Studio's Loop level does in Sets made before needs the person's decision (the write-up says so). Left open for that.

`src/grain.rs:910`: Loop halves each grain's length, so about two overlap, but the level is still divided as for four (`rate * size`, line 1322). Example: Hold a note in Grain Studio with Grain Size 100 ms and switch Mode from Classic to Loop: the divisor stays sqrt(4) with only two grains sounding, so the level drops by about 3 dB.

**Fix:** Use the halved size in the overlap count in Loop mode. This changes the level of existing Sets, so decide whether that is wanted.

### - [ ] 1801. Resetting the Saturating Limiter leaves a little of the old sound in its Color filters (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/fx4.rs:1726`: `reset` clears the look-ahead and the envelope, but not the `tilt` low and high shelves. Example: Color turned away from 0 with loud bass playing, then the device is reset while the sound is loud: the first samples afterwards carry the shelves' old state, a faint thump or tick where silence is expected.

**Fix:** Reset the four `tilt` filters there too.
