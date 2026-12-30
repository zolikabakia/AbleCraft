# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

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

### - [x] 1103. An export or freeze loses the Convolution Reverb's sound while one of its controls is automated (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Offline, the Convolution Reverb builds a changed response just before the next block needs it and swaps it in as live (`swap_in`): the delay line and the ringing sound stay.
- **To verify:** `convo::tests::a_control_swept_in_a_render_keeps_the_sound`

`src/convo.rs:207`: Offline, every changed value of Decay, Predelay, Low Cut or High Cut calls `rebuild`, which makes empty lanes and sets `pos` to 0, while live the old sound is carried over. Example: Export a song with a High Cut sweep drawn over 8 bars on a Convolution Reverb. The value changes every 64-sample block, so the 1,024-sample block is never filled and the reverb is silent for the whole sweep, though it was heard live. A single step cuts the ringing tail dead.

**Fix:** Offline, build at once but swap the new response in as `take_built` does, keeping the delay line, `prev`, `acc`, `out` and `pos`.

### - [x] 1104. Switching a band off in the Three-Band EQ hardly removes it, and Three-Band Dynamics (src/fx3.rs:596) barely controls its low band (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. A real crossover (`dsp_common::ThreeBand`, fourth-order Linkwitz-Riley, the low band turned as the other two) in the Three-Band EQ, Three-Band Dynamics and, the same mistake, the Band Shaper: a band switched off is gone, and the bands together leave every level as it was.
- **To verify:** `fx::measured_sound_tests::a_band_switched_off_is_gone`

`src/fx2.rs:88`: The middle is made as `x - low - high`, and because the low and high filters shift phase, much of the bass and treble stays in that middle band. Example: With the default Freq Low of 250 Hz and Low On switched off, 50 Hz drops only 5 dB and 100 Hz comes out about 1 dB louder. In Three-Band Dynamics with Low Gain at -24 dB and the 120 Hz crossover, 50 Hz isn't reduced at all.

**Fix:** Split with a real crossover, where the middle goes through its own high-pass and low-pass at the two split points.

### - [x] 1105. Velocity does nothing on the Hi-Hat, Cymbal and Clap Synths, and nothing on the Snare Synth's noise (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The noise of the Hi-Hat, Cymbal, Clap and Snare Synths goes by the velocity.
- **To verify:** `fx::measured_sound_tests::a_soft_hit_is_softer_on_every_drum_synth`

`src/inst.rs:1327`: `noise_sum` (lines 1327, 1338, 1345) is never multiplied by `x.vel`; only `y` is, and `y` is 0.0 for hat, cymbal and clap. Example: A hi-hat pattern with velocities 20 and 127 on Hi-Hat Synth plays every hit equally loud. On the Snare Synth a ghost note keeps full-level noise while only its tone gets quieter.

**Fix:** Multiply each voice's contribution to `noise_sum` by `x.vel`.

### - [x] 1106. String Physics rings on after the key is let go, and Damping does almost nothing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. Each trip round the string fades by Damping for as long as the trip takes.
- **To verify:** `fx::measured_sound_tests::a_string_is_damped_and_in_tune`

`src/inst.rs:1101`: `damp` is worked out as a per-sample fade (line 1052), but it is applied only once each trip round the string, so the release takes about as many times too long as the string has samples. Example: At 48 kHz with the default Damping of 120 ms, middle C takes about 8.1 s to die away after release, against 8.6 s when held. At the shortest Damping, 10 ms, it still rings for about 5 s.

**Fix:** Raise `damp` to the power of the string's length (`damp.powf(x.len)`) for each trip.

### - [x] 1107. The Spectral Resonator doesn't ring at the pitch it is set to (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. Each bin rings at the frequency of the harmonic that lights it, the bins of one harmonic in step.
- **To verify:** `fx::measured_sound_tests::the_spectral_resonator_is_in_tune`

`src/fx4.rs:1434`: Each frequency bin is played back at the bin's own centre, a multiple of 46.9 Hz at 48 kHz, and Pitch only decides how loud each bin is. Example: At the default Pitch 48 (C3, 130.8 Hz) the strongest tone is 140.6 Hz, more than a semitone sharp. Neighbouring low notes often ring at the same frequencies, so the device can't be tuned to a song.

**Fix:** Advance each bin's phase by the frequency of the harmonic that lit it, instead of by `b * HOP / FFT_N`.

### - [x] 1108. String Physics plays flat, more so the lower Brightness is and the higher the note (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The string's loop is shorter by the low-pass's phase delay (`dsp_common::one_pole_at`), at note-on and with the pitch bend.
- **To verify:** `fx::measured_sound_tests::a_string_is_damped_and_in_tune`

`src/inst.rs:1095`: The loop length is exactly `sr / f`, but the one-pole low-pass in the loop (line 1100, coefficient `bright` 0.15 to 0.95) adds its own delay, which nothing subtracts. Example: At 48 kHz, A4 with Brightness 0 has a loop of 109.1 samples plus about 5.4 from the filter, so it sounds about 85 cents flat. At the default Brightness, C6 is about 30 cents flat against the other instruments.

**Fix:** Take the low-pass's phase delay at the note's frequency off `x.len`, at note-on and in the per-block update, as the Duo Synth's Plucked engine does with its 0.5.

### - [x] 1109. The Resonators ring out of tune on higher notes, and Color changes their pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The combs are read between samples (`read_at`) and are shorter by their low-pass's phase delay.
- **To verify:** `fx::measured_sound_tests::the_resonators_are_in_tune`

`src/fx2.rs:563`: Each comb's length is cut to a whole number of samples (`(self.sr / f) as usize`), and the delay of the `damp` low-pass in the loop is not subtracted. Example: At 48 kHz, Note I 96 with a pitch of +24 needs 5.73 samples and gets 5, more than two semitones sharp before the filter's delay. At Color 100 (`lp` 0.05) a 392 Hz resonator gains about 15 samples on 122, roughly two semitones flat.

**Fix:** Read the line at a fractional length and take the low-pass's phase delay off it.

### - [x] 1110. Switching Grain Studio's Filter off almost silences it when the filter type is HP 12 or BP 12 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. Switched off, the filter is an open low-pass whatever type is chosen.
- **To verify:** `fx::measured_sound_tests::grain_studio_with_its_filter_off_is_unfiltered`

`src/grain.rs:792`: Off only sets the cutoff to 20 kHz; the per-voice filter still runs with the chosen type (lines 1201-1208 and 1279-1287). Example: Set Filter Type to HP 12 and turn Filter off to hear the dry grains. Every voice then goes through a 20 kHz high-pass, so the instrument is nearly silent instead of unfiltered.

**Fix:** Skip the per-voice filter when `filter` is off, or force a low-pass then.

### - [x] 1111. Bass Mono in the Stereo Utility leaves most of the bass in stereo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The side goes through a high-pass at Bass Freq, as in the Stereo Widener.
- **To verify:** `fx::measured_sound_tests::bass_mono_narrows_the_bass`

`src/fx.rs:621`: It subtracts a low-passed copy of the side signal (`s -= low`), and the low-pass's phase shift keeps the two from cancelling. Example: With Bass Mono on at the default 120 Hz, stereo bass at 60 Hz is only 2.8 dB narrower and at 100 Hz it is about 1 dB wider. A mix checked for vinyl or a mono club system still has its low end in stereo.

**Fix:** Run the side through a high-pass at Bass Freq instead, as the Stereo Widener does (src/fx5.rs:398).

### - [x] 1112. The Stereo Widener's delayed right side can be lost after a short sound, then come out later in the wrong place (#657 again, in other devices) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The Stereo Widener's tail is its Delay, the Resonators' their longest ring (at least two rounds of the loop, at most 10 s). #657 looked at the devices with delays of their own name only.
- **To verify:** `fx::measured_sound_tests::a_delayed_side_and_a_low_ring_keep_their_device_awake`

`src/fx5.rs:373`: It has no `tail_samples`, so the engine rests it after 192 silent samples, while Delay goes up to 30 ms (1,440 samples at 48 kHz). The Resonators (src/fx2.rs:530) also report no tail, and their low notes repeat after more than 192 samples. Example: A click goes through Stereo Widener with Delay 30 ms: the left click plays, the device rests about 4 ms later, and the right click stays in the buffer until the next sound wakes the device. A short hit into Resonators at Note I 24 can rest before the first repeat, so it never rings.

**Fix:** Return the delay from `tail_samples` in the Widener, and the longest comb's ring time in the Resonators.

### - [x] 1114. Turning Freeze off in Spectral Delay replays old sound from before the freeze (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. What comes in goes on into the history while frozen.
- **To verify:** `fx::measured_sound_tests::spectral_delay_keeps_its_history_straight`

`src/fx4.rs:1245`: While frozen, nothing is written to the history, but its position (`*fr += 1`) keeps moving, so afterwards the delay reads slots that still hold the earlier sound. Example: Play a loud chord, switch Freeze on, stop playing for ten seconds, then switch Freeze off with Delay Time at 2 s. Pieces of the old playing burst out for up to two seconds, and Feedback repeats them.

**Fix:** Keep writing the incoming frames (or silence) to the history while frozen.

### - [x] 1115. Auto Filter's synced Random LFO can skip a step and hold one value for two cycles (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. Synced, a value is drawn whenever the number of the cycle changes, counted from the song's position.
- **To verify:** `fx::measured_sound_tests::the_synced_random_lfo_never_skips_a_cycle`

`src/fx.rs:472`: A new value is drawn only when the phase is seen to wrap inside a block, but with Sync on the phase is set again from the song position at every block start (line 361). A wrap on a block boundary is missed when the f32 sum ends just under 1.0. Example: At 120 BPM and 48 kHz a 1/4 cycle is exactly 375 blocks of 64 samples, so every wrap falls on a block boundary. When the last addition gives 0.9999999, the next block sets the phase to 0 with no wrap seen, and the cutoff stays where it was for another beat.

**Fix:** When synced, draw the value whenever the whole cycle number `floor(beats / rate)` changes.

### - [x] 1116. Stutter Repeat starts a repeat off its grid when the song loop jumps back (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. After a jump in the song's position the next repeat waits for its line, as at a start.
- **To verify:** `fx::measured_sound_tests::a_stutter_waits_for_its_line_after_a_jump`

`src/fx3.rs:750`: Any change of cycle number triggers it once `self.cycle` is set; the `on_line` check applies only when playback starts. Example: Interval 1 Bar with a loop from beat 2 to beat 6: at each jump back to beat 2 the cycle goes from 1 to 0, so a slice is caught and repeated from beat 2. It should wait for beat 4.

**Fix:** After a jump in song position (`cyc` lower than, or more than one above, `self.cycle`), require `on_line` as at a start.

### - [x] 1117. The Drum Sampler Kit cuts ringing hits with a click (#242 again, in another device) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. A cut kit voice (choke group, Hat Choke, Stop) fades over 4 ms from the moment it is cut. #242 gave the fade to the Sampler's voices; the kit has its own.
- **To verify:** `fx::measured_sound_tests::a_cut_kit_hit_fades`

`src/fx.rs:1308`: Choke groups (line 1308), Hat Choke (line 1315) and `all_notes_off` on Stop (line 1329) set `v.on = false` at once, with no fade. Example: A closed hat on F#1 cuts a loud open hat on A#1, or Stop is pressed during a long 808 kick. The waveform drops from its current level to zero in one sample, which is heard as a click.

**Fix:** Give `KitVoice` a short release of a few ms and start that instead.

### - [x] 1118. Spectral Delay's Tilt and Spray stop working properly at long Delay Times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The history holds the longest Delay Time with full Tilt and Spray.
- **To verify:** `fx::measured_sound_tests::spectral_delay_keeps_its_history_straight`

`src/fx4.rs:1239`: The history holds about 2 s, but Tilt can ask for up to 1.8 times the Delay Time and Spray adds up to the Delay Time again, and everything past the end is clamped to one value. Example: At 48 kHz with Delay Time 2000 ms (375 frames) and Tilt 100 %, the top frequencies ask for about 675 frames and are clamped to 399. All the upper bins come back together instead of spreading out. Spray does the same above about 1 s.

**Fix:** Size `frames` in `prepare` for the longest time with full Tilt and Spray (about 2.8 times 2 s).

### - [x] 1119. The Wavetable Synth lets part of its sound past the filter and the velocity (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The stereo part has a filter of its own with the same settings and goes by the velocity.
- **To verify:** `fx::measured_sound_tests::the_wavetables_sides_are_filtered`

`src/inst.rs:705`: The stereo part `(sum[0] - sum[2]) * 0.1 * e` is added from the raw oscillators, after the low-pass and without the `(0.4 + 0.6 * x.vel)` factor. Example: Set Cutoff to 100 Hz with a saw-like Position and the default 10 cents of detune, then play a high note. The filtered part is almost gone, but a bright, detuned, unfiltered buzz stays on the left and right.

**Fix:** Filter the side signal too (a second filter per voice) and scale it by the same velocity factor.

### - [x] 1120. A controller's NRPN data can change the pitch-bend range (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. CC 98 and 99 (an NRPN picked) end the bend-range selection in the synths, Grain Studio's player and Cycle Blend, as the MPE input already did (#742).
- **To verify:** `inst::tests::the_bend_range_follows_rpn_0`, `grain::tests::the_bend_range_follows_rpn_0`, `cycleblend::tests::cycle_blend_takes_bend_pedal_and_panic`

`src/inst.rs:318`: RPN 0 stays picked until another RPN comes; CC 98 and 99 (NRPN select) are ignored, so a later CC 6 meant for the NRPN sets `ev.7`. src/grain.rs:1054 and src/cycleblend.rs:624 do the same. Example: A keyboard sends RPN 0 with 2 semitones and no null RPN, then an NRPN edit (CC 99, CC 98, CC 6 = 40). The bend range becomes 40 semitones, and the next small wheel move jumps the pitch far away.

**Fix:** Clear the RPN bits on CC 98 and CC 99.

### - [x] 1121. A long held Cycle Blend note in Loop mode drifts in speed and finally stops moving (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:28 UTC. The voice's time is counted in f64.
- **To verify:** `cycleblend::tests::a_long_held_note_keeps_its_speed`

`src/cycleblend.rs:782`: `v.t` is an f32 number of seconds that grows by `speed / sr` each sample, and that step falls below what an f32 can add. Example: At 48 kHz and Speed 100 %, a drone held past 64 s runs about 10 % fast, past 128 s about 27 % slow, and past 512 s it freezes on one cycle. At Speed 10 % it freezes after about a minute.

**Fix:** Keep `t` as f64, or wrap it to the loop's length.
