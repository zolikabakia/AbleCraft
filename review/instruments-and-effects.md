# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(89).md`](../ISSUES(89).md).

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

### - [ ] 1601. A ringing drum hit is cut dead with a click when Decay is turned or automated down (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/inst.rs:1382`: In `DrumSynth::process` a voice ends once its age passes `dec * 8.0 + 0.05`, using the Decay of now, however loud its envelope still is. Example: Cymbal Synth, Decay 4000 ms, one hit; 1 s later Decay is automated to 100 ms. The limit becomes 0.85 s, so the voice is switched off at once while its envelope is still about 0.78: a step to silence.

**Fix:** End the voice when its envelope (and the clap's bursts) has died away, not by its age against the current Decay.

### - [ ] 1602. The Auto Filter's Comb type can crackle or sound gritty while its frequency moves (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/fx.rs:629`: The comb works out its delay `d` once per 16-sample stretch and jumps the read place to it, while the other types glide and the delay devices fade (#1537, #1541). Example: Type Comb, Resonance 80 %, LFO Amount 50 % (or Frequency automated) on a bright sound: the read place steps every 16 samples, adding a buzz near 3 kHz at 48 kHz. A large knob move is a click that then repeats in the feedback.

**Fix:** Glide `d` across the stretch from the last one's value, or fade between the two places with `Faded`.

### - [ ] 1604. The Bus Compressor holds the sound down after a pause, however long the pause was (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/fx3.rs:517`: It gives no `tail_samples`, so the engine rests it after three silent blocks (about 4 ms) and its release stands still until sound returns; Three-Band Dynamics, Transient Shaper and Band Shaper keep their followers the same way. Example: Bus Compressor on Auto release, a loud part held down by 12 dB, then 5 s of digital silence and a quiet part: the quiet part starts about 8 to 12 dB too low and swells up over a second, though the release should have ended during the pause.

**Fix:** Give each a tail as long as its release, or let the followers fall by the time that passed while it rested.

### - [ ] 1605. Tempo Echo's Repitch glide never reaches a long delay time, and Freeze then dulls the sound (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/fx.rs:922`: `cur` is an f32, and once 0.0005 of what is left is under half its smallest step it stops moving: 8 samples short at 2 s and 48 kHz, 16 at 4 s. Freeze counts more than 4 samples as still gliding, so it never goes over to its still, whole-sample read (#1362). Example: 48 kHz, Transition Repitch, the time turned from 500 ms to 2 s, then Freeze: the read stays 7.8125 samples short, between two samples and still moved by Wobble, so the frozen loop loses its highs with each pass.

**Fix:** Keep `cur` in f64, or go straight to the target once it is a few samples away.
