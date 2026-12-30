# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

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

### - [x] 1246. The Chorus in Ensemble mode gets louder and louder without end when Feedback is near its top (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. What the Ensemble feeds back is its three voices at 0.5 (at most as loud as the line they are read from); the output keeps 0.55. The feedback of all three modes is held to -2..2, as Granular Delay's.
- **To verify:** `fx4::tests::the_chorus_dies_away_at_full_feedback` (Ensemble at Amount 0 and 75, inverted, and the other modes).

`src/fx4.rs:236`: Its three taps have weights summing to 2.0 and are scaled by 0.55, so the wet signal is 1.1 times the line. That goes straight back in at up to 0.95 (`self.fb[c] = y`, line 248), a loop gain of 1.045 with nothing limiting it. Example: Mode Ensemble, Feedback 95 %, Invert off, any short sound. In a standalone copy of the loop (0.1 s of 110 Hz, then silence) at the default Amount of 75 %, the wet level passed 80 within 4 s, 4e4 within 6 s and 1e13 within 12 s. At Amount 0 it passed 700 within 2 s. The track runs away to full-scale noise, until the numbers overflow and the engine resets the device.

**Fix:** Scale the feedback tap so its weights sum to at most 1 (acc * 0.5 for `fb`, keeping 0.55 for the output), and clamp the feedback as Granular Delay and Multi Drive do.

### - [x] 1247. Duo Synth's Plucked engine plays sharp, more so on higher notes and at brighter Shape settings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:52 UTC. The Plucked string is shortened by what its loss filter holds back at the Shape it has (0 to 0.5 sample), not always by half a sample - the third place of #1108's and #1109's mistake: that fix looked at the one-pole filters, and this one is written another way.
- **To verify:** `fx::...::a_plucked_engine_is_in_tune` (three notes, four Shapes, within 6 cents).

`src/inst/duo.rs:188`: The string is always shortened by 0.5 sample, but its loss filter is only `d = 0.5 * (1 - shape)` samples late, so 0.5 is right only at Shape 0. This is the tuning fault of #1108 and #1109 in a third place. Example: Engine A Plucked at 48 kHz, measured in a standalone copy of the loop. C6 is 13 cents sharp at Shape 66 % (Engine A's default) and 19 cents at 100 %. C7 is 25 and 38 cents sharp. Beside a Shaped Engine B on the same note, the two beat against each other, though the code comment says they stay together.

**Fix:** Work out `d` first and use `sr / f - d` as the delay.

### - [x] 1248. Cycle Blend can turn a sample with a DC offset into a loud DC-like sound, or into silence (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:52 UTC. A sample that never crosses zero is analysed without its offset; with no crossing even then the cycles start where the attack ends, and reading stays inside the sample.
- **To verify:** `cycleblend::tests::a_sample_with_an_offset_plays_as_its_tone_does`.

`src/cycleblend.rs:319`: When no upward zero crossing follows the attack, `i0` falls back to an ordinary sample, but `cross(i0)` still extrapolates the line through two samples to zero. That can land thousands of samples before the start or past the end. `read` then extrapolates from the first two samples. Example: A sample that stays positive (a DC-offset recording or a one-sided waveform) with neighbours 0.5 and 0.50001 at `i0` gives p of about -50,000. The cycles are cut from x[0] + (x[1] - x[0]) * -50,000, so `rms_max` can be hundreds of times full scale. With Amp From on Flat, a note plays at that level. If the slope is negative, p lands past the end, no cycles are found and the instrument is silent.

**Fix:** Use `i0 as f64` as the start when `up(i0)` is false, and clamp the position in `read` to 0..n-1.

### - [x] 1249. Resonant Body gets much louder and more distorted the lower Tune is, and at higher sample rates (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:52 UTC. Each mode's gain is multiplied by sin w over what that is at Tune 220 Hz and 48 kHz: the default sounds exactly as before (its golden sound is unchanged), and every other Tune and rate is as loud.
- **To verify:** `fx::...::a_resonant_body_is_as_loud_at_any_tune`.

`src/fx4.rs:97`: Each mode's input gain is `amp * (1 - r) * 3`, which leaves out the resonator's 1 / (2 sin w) gain at its own frequency. The peak gain is therefore about 1.5 / sin(w), and it goes into a tanh. Example: By the formula at 48 kHz, a held tone at the body's pitch is raised about 34 dB at Tune 220 Hz, 49 dB at 40 Hz and 15 dB at 2 kHz. A -20 dB tone at 220 Hz comes out as a clipped square wave. The same Set at 96 kHz drives the tanh 6 dB harder, so it sounds different.

**Fix:** Multiply the input gain by sin(w), with a constant chosen to keep today's level at the default Tune.

### - [x] 1250. The Bus Compressor's Auto release holds the level down for over a second after a single short peak (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:52 UTC. The slow follower has an attack of its own, 200 ms.
- **To verify:** `fx::...::auto_release_tells_a_hit_from_a_loud_part`.

`src/fx3.rs:502`: The quick and slow followers use the same attack (`att`), so any peak that fills the quick one fills the slow one too. The reduction then stays at 70 % with a 1.2 s release. The comment says short peaks recover fast. Example: Release Auto (the default), Attack 1 ms, Threshold -30 dB, one 5 ms drum hit reduced by 10 dB. The music after it is still held down by about 7 dB just after the hit and about 3 dB a second later, as if the loud part had been sustained.

**Fix:** Give the slow follower its own much longer attack (for example 100-300 ms), so only sustained reduction builds it up.

### - [x] 1251. Letting go of an Electric Piano key can make the note ring longer than holding it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:52 UTC. With the key up the faster of Decay and Release counts, as in Mallet Physics.
- **To verify:** `fx::...::a_let_go_electric_piano_key_rings_no_longer_than_a_held_one`.

`src/inst.rs:826`: On release the level follows only the Release rate (`rk`), even when Decay is the faster of the two. Mallet Physics takes the faster one (`decays[k].min(rk)`). Example: Decay 200 ms, Release 3000 ms. A held note has almost died away after a second. The same note released after 50 ms rings on for many seconds, as it switches to a time constant 15 times longer.

**Fix:** Use `dk.min(rk)` once the key is up.

### - [x] 1253. The Bounce MIDI effect asks for memory on the audio thread in every block, even with no notes playing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:48 UTC. `bounce_times` works each time out as it is taken, and Bounce's waiting notes have their room from the start.
- **To verify:** `engine::...::midi_effects_on_busy_chords_ask_for_no_memory` now has a Bounce in its chain.

`src/fx5.rs:520`: `bounce_times` makes a new Vec, and `midi_fx_timed_apply` (src/engine.rs:2184) calls it each time it runs, before it looks for notes. The project allows no allocation there, and the test for it covers Strum, CC Control and Latch but not Bounce. Example: Put Bounce on a MIDI track and play the Set, or leave it idle. Each audio block allocates and frees once per Bounce device. When the system's allocator is busy (a sample loading, another thread freeing a lot), the callback waits and the sound can drop out at small buffer sizes.

**Fix:** Work the times out as an iterator or into a fixed [f64; 24], only when a note-on comes in, and add Bounce to `midi_effects_on_busy_chords_ask_for_no_memory`.
