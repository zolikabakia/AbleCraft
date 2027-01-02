# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(138).md`](../ISSUES(138).md).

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
- **Validation 2027-01-02 (separate reviewer), partial:** The resonant saws are right again (840 tried from 41 to 330 Hz, Q 0.7 to 20: none that was right before dc3e59839 is wrong now, and `a_resonance_is_not_the_pitch` fails with the vote and the comparison out). But high sounds rich in overtones, which the finding names and dc3e59839 mostly had right, are again taken an octave or more too low: of the 23 semitones from C6 up, a plain saw is wrong at 8 at 44.1 kHz, 7 at 48 kHz and 4 at 96 kHz, a square at 3, 3 and 1 (saw at 1318.5 Hz, 44.1 kHz: 659.2; at 3136 Hz, 48 kHz: 784.2). src/cycleblend.rs, `high` in `analyse`: a lag of several periods fits a little better than the one period, by more than the 0.01 allowed (likely as it falls nearer a whole sample). Fix: allow 0.06: tried, all those saws and squares and both tests came out right, and the resonant saws stayed as they are; but loud formants at 2.3 and 3 kHz got slightly worse, so better (not tried) allow it only when the longer lag is a whole multiple of the short one. Test saws and squares on each semitone from 1 to 4 kHz at 44.1, 48 and 96 kHz. Also left: low notes of 82 to 147 Hz with very strong formants at 2.3 or 3 kHz and vibrato are still taken for the formant (17 of 220 made-up voices, all right before dc3e59839).
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Cycle Blend looks for the pitch in three ranges: 50 to 1000 Hz as before, up to 4 kHz on a finer copy, and down to 25 Hz with a longer window, taking the outer ones only where they fit clearly better.
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: which of the three ranges it is, is settled once for the whole sound, over up to 24 places in it. High only when no longer period, down to 50 Hz, fits better; low only when none above 50 Hz fits. Everything else is analysed as before this cycle. A resonance of Q 20 within an octave or three of the note was taken for the pitch before this cycle too, and still can be
- **Fixed again:** 2027-01-02 09:18 UTC. Third round: a longer period is preferred to the short one only when it fits better by more than 0.15 (it was 0.01), and the short one only when the sound is as loud all through each of its periods (`evenness`, with the note's own fading taken out): a formant's ringing dies away within each period of the voice, a high note's wave doesn't. So saws and squares from C6 up are their own pitch again, and low notes with strong formants and vibrato aren't taken for the formant. Only `analyse` in src/cycleblend.rs chooses between the ranges
- **To verify:** `low_and_high_sounds_are_cut_into_their_cycles`; for the last fix: `cycleblend::tests::a_resonance_is_not_the_pitch` (184 resonant saws), `low_and_high_sounds_are_cut_into_their_cycles`. Not shown by a test: that the high range needs the comparison with longer periods; with that alone taken out, none of these sounds goes wrong, as the vote over the whole sound is enough for them; for the last fix: `cycleblend::tests::bright_high_notes_and_loud_vowels_keep_their_pitch` (saws and squares on each semitone from 1 to 4 kHz at 44.1, 48 and 96 kHz, fading bells, and notes of 82 to 147 Hz with formants at 2.3 and 3 kHz and vibrato), with `a_resonance_is_not_the_pitch` and `low_and_high_sounds_are_cut_into_their_cycles`; it fails with the 0.15, the evenness or the fade taken out

`src/cycleblend.rs:263`: The pitch search only covers periods from 1/1000 s to 1/50 s: a lower sound finds no pitch (or a harmonic) and falls back to 110 Hz, and a higher one is taken an octave or more too low. Example: Load a bass sample on E1 (41 Hz): its period is about 293 samples at 12 kHz, past tau_hi = 240, so most frames are unvoiced and the cycles are cut near 110 Hz. Load a 2 kHz bell: the first lag allowed is two periods, so each stored cycle holds two periods and notes sound an octave too high.

**Fix:** Widen the search to about 25 Hz - 4 kHz, with a longer window for the low end and less decimation for the high end.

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

### - [x] 1893. In an export of "Main mix and each track", a CLAP plug-in that reports a new latency through `request_callback` is never started again, so its part drifts out of time (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 07:36 UTC, commit `ce4482ca3` (Medium review of the builder's changes)
- **Fixed:** 2027-01-02 09:18 UTC. An offline render takes a plug-in's call for the main thread itself, on the thread it renders on (`Asks::service_here`): nothing else uses those instances, and an export of each track runs on worker threads, where the call never came and the restart it asks for with it. The VST3 host asks for restarts without such a call
- **To verify:** `engine::restart::tests::an_export_on_another_thread_starts_it_again` (counts the restarts on the worker threads; a plug-in that asks directly, and one that asks from its call), and the CLAP host's own `a_restart_asked_for_on_the_main_thread_is_seen`. With a real plug-in: see docs/TRY-OUTS.md

`src/engine/restart.rs:318`: `restart_offline` calls `a.service()`, but `GuiLink::service_callback` returns at once unless the thread is the main one, and `export_stems_to` renders every file (Main too) on `par::map` worker threads. Example: A CLAP look-ahead limiter asks for a callback from `process` and calls `request_restart` in `on_main_thread`. Its look-ahead is automated from 0 to 10 ms at bar 5. Exported as a single mix on the main thread it is restarted and stays in place. Exported with stems, the callback flag is never served, `restart_wanted` stays false, Delay Compensation keeps the old latency, and both Main.wav and that track's stem are 10 ms late for that part from bar 5 on.

**Fix:** For an offline engine, give the instance its callback on the thread that owns it (as `Instance::service_callback` in `prepare` already does), or hand the callback to the main thread.

### - [x] 1894. After a restart, a CLAP instrument can get a sustain pedal, mod wheel or pitch bend back that the player had already reset, so notes hang or sound bent (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 07:36 UTC, commit `ce4482ca3` (Medium review of the builder's changes)
- **Fixed:** 2027-01-02 09:18 UTC. CC 121 (Reset All Controllers) forgets that channel's remembered controllers, except those the MIDI standard says it leaves (bank, volume, pan, 70 to 79 and 91 to 95), so a restart doesn't bring them back; and of a message said twice while the plug-in is away the last one keeps its place at the end
- **To verify:** the CLAP host's own `controllers_that_were_reset_stay_so_after_a_restart`, and `engine::restart::tests::a_note_begun_meanwhile_is_in_tune`

`vendor/soundcraft-clap-host/src/plugin.rs:510`: `midi` remembers each controller for `activated()` to send again, but it skips Reset All Controllers (CC 121) as a channel mode message without clearing what it remembered. Example: The pedal goes down (B0 40 7F), then the keyboard or its panic button sends CC 121 (B0 79 00), which reaches the plug-in through `live_midi`. The plug-in releases the pedal, but `controllers` still holds [B0, 64, 127]. A latency change then restarts the plug-in, `activated()` queues pedal-down again, and every later note sustains until the pedal is pressed and released.

**Fix:** On CC 121, drop that channel's entries from `controllers`.

### - [x] 1895. A note begun while a hosted CLAP instrument is being restarted plays in the wrong tuning on a track with a tuning of its own (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 07:36 UTC, commit `ce4482ca3` (Medium review of the builder's changes)
- **Fixed:** 2027-01-02 09:18 UTC. What is passed on to a plug-in that comes back is passed on under its track's tuning, as its notes are
- **To verify:** `engine::restart::tests::a_note_begun_meanwhile_is_in_tune`, which fails without the tuning

`src/engine/restart.rs:162`: `pass_on` calls `p.note_on` on the interface's thread, outside `soundcraft_dsp::with_tuning`, and `ClapPlugin::push_on` reads `tune_cents` at that moment to queue the note's tuning. Example: A track uses its own quarter-tone tuning with a CLAP synth. The synth asks for a restart during playback, and a clip note starts while `Resting` holds its place. `pass_on` strikes the note with no local table, so `tune_cents` gives the global value and the tuning event is missing or wrong. The note sounds up to 50 cents off for its whole length, while its neighbours are in tune.

**Fix:** Run `pass_on`'s notes inside `with_tuning` with the track's `tuning` table.

### - [x] 1896. Granular Delay can play a long synced repeat more than a second early and off the beat when Frequency is low and Pitch isn't 0 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 07:36 UTC, commit `ce4482ca3` (Medium review of the builder's changes)
- **Fixed:** 2027-01-02 09:18 UTC. The Granular Delay's longest synced time leaves room for Spray and for how much later than its start a turned grain reads (Random Pitch's share of it too), so those grains stay on their beat; shorter times are as they were
- **To verify:** `fx3::tests::long_turned_grains_stay_on_the_beat`, which fails with each of the three parts taken out

`src/fx3.rs:360`: `GD_LONGEST` went from 24.1 to 25.495 s and leaves room only for Spray, but a grain also needs `drift` (pitched down) or `extra` (pitched up), up to about 2 s at 1 Hz; `.min(most)` then cuts the time short. Before this change such a time was halved and stayed on the beat. Example: Sync on, 2 Bars of 7/4 at 33 BPM (25.45 s), Frequency 1 Hz, Pitch -36. The grain is 2 s long, so drift is 1.75 s and `most` is about 24.25 s. The repeat starts 24.25 s back in place of 25.45 s, 1.2 s early. The old limit of 24.1 s halved it to 12.73 s, which is on the beat.

**Fix:** Subtract the current drift or extra and Spray from the line's length when calling `fits`.
