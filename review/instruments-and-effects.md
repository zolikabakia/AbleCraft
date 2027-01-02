# Code review findings: Instruments and effects

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(114).md`](../ISSUES(114).md).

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

### - [ ] 1800. Grain Studio's Loop mode is about 3 dB quieter than Classic at the same settings (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Checked:** 2027-01-01 09:07 UTC. Not changed: what Grain Studio's Loop level does in Sets made before needs the person's decision (the write-up says so). Left open for that.

`src/grain.rs:910`: Loop halves each grain's length, so about two overlap, but the level is still divided as for four (`rate * size`, line 1322). Example: Hold a note in Grain Studio with Grain Size 100 ms and switch Mode from Classic to Loop: the divisor stays sqrt(4) with only two grains sounding, so the level drops by about 3 dB.

**Fix:** Use the halved size in the overlap count in Loop mode. This changes the level of existing Sets, so decide whether that is wanted.

### - [x] 1900. A CLAP plug-in that refuses to activate again after its restart stays off until the Set is opened again, and only the log says so (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:11 UTC. A plug-in that refuses to start again is tried again with the next change of a control (AbleCraft's, or in its own window) or of its patch, at most every 0.2 s; a control moved meanwhile reaches it before that start (`params.flush`). Notes and controllers it can't hear are no longer kept for later; the keys still held sound when it is back. A notice names the plug-in and its track, once for each refusal, also when a Set opens with one; an export says that its part is missing, and Freeze, Bounce and Consolidate are not made without it. The same in the VST3 host, which had the same fault
- **To verify:** `plugin::tests::a_plugin_that_refused_is_tried_again_with_the_next_change` in both hosts (`-p soundcraft-clap-host`, `-p soundcraft-vst3-host`), and `app::patch_tests::a_plug_in_that_refuses_to_start_is_named_and_comes_back` (notice, export, Freeze, Undo, a control moved, a Set opened); with real plug-ins: docs/TRY-OUTS.md

`vendor/soundcraft-clap-host/src/plugin.rs:378`: Inactive it isn't processed, so it can't ask again; moving the control back or giving it another patch doesn't help. Example: Shown with the tests' plug-in made to refuse one latency: afterwards it is inactive, asks for nothing, and stays so after the control is moved back and after another patch. An effect passes its sound through untouched, a synth is silent.

**Fix:** When `activate` fails in a restart, try once more with the next change of a control or patch, and show a notice that names the plug-in.

### - [ ] 1901. By reading: in an export an assistant starts (src/mcp_live.rs, on a thread of its own) a CLAP plug-in that asks for its restart from `on_main_thread` never gets that call, as `service_callback` does nothing off the main thread, so a latency automated along the way isn't counted for it (Low)

- **Status:** Open
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Checked:** 2027-01-02 11:11 UTC. Already handled, nothing changed (2027-01-02): since #1893 an offline render gives each plug-in the call it asked for on the thread that renders (`Rt::restart_offline`, `service_here`), so which thread exports makes no difference; and an assistant's export of a Set with hosted plug-ins is refused before it starts (src/mcp_live.rs). Test: `engine::restart::tests::an_export_on_another_thread_starts_it_again`. For the validation to close

`src/engine/restart.rs:313`: Saved latencies are. Example: An assistant exports a Set where such a plug-in's look-ahead is automated: that track lies off by the look-ahead from there on.

**Fix:** Give an offline instance its callback on the thread that renders it, or say it in the docs.

### - [x] 1914. Cycle Blend still takes some high sounds several waves at a time: two saws 14 cents apart from about 3.3 kHz up at 44.1 kHz (3.7 kHz at 48, 96 and 192; 2.8 kHz with a little noise), as their beating makes them uneven, and bells of 1.2 to 3.9 kHz that fade into noise (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. A tone whose loudness swings slowly (the curve of the third degree that fits it best is taken out) is no longer taken for one struck in every period of a lower note, so detuned notes that beat and a deep tremolo keep their pitch; and a stretch where no pitch fits at all, as in a bell's noise, no longer votes against it. Measured over some 2,000 made sounds at four rates: 14 cents 19 wrong of 112 before, none now; 20 cents 41 before, 2 now; bells fading into noise 152 of 416 before, none now; lower notes with a resonance or a loud vowel as before. Beats of 50 a second and more (30 cents above 2.5 kHz) can't be told from a low note and stay. No golden sound changed
- **To verify:** `cycleblend::tests::high_sounds_that_beat_or_fade_into_noise_keep_their_pitch`, with `a_resonance_is_not_the_pitch` and `bright_high_notes_and_loud_vowels_keep_their_pitch`

`src/cycleblend.rs:324`: All were wrong before this cycle too; dc3e59839 had most of them right. Example: Load a detuned saw lead sampled at 3,729 Hz: the pitch found is 931 Hz, so notes sound two octaves high.

**Fix:** Judge `evenness` over fewer periods, or let a slow swell pass, as the fade does.
