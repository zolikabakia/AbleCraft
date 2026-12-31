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

### - [x] 1444. Stutter Repeat skips a whole Interval when sound comes back just after its line following a silence (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. Stutter Repeat follows the song while it rests (`set_transport` still runs): on waking, a line passed in the silence counts, with its slice silent so far; only a real jump starts it over
- **To verify:** `effect_tests::a_stutter_catches_a_hit_after_a_silence` (on a track, by the engine)

`src/fx3.rs:738`: The engine rests the effect after Grid + Gate of silence, so `process` doesn't run and `next_q` goes stale. The jump check (#1116) then takes the wake-up for a song jump and resets `cycle`, so the repeat waits for the next line. Example: Defaults (Interval 1 Bar, Grid 1/16, Gate 8): the track is silent for more than 2.25 beats, then a hit lands 10-20 ms after the bar line (played by hand, or swung). On waking, |quarters - next_q| > 0.01 sets cycle to i64::MIN. `on_line` is false, so the bar gets no stutter. With quiet noise keeping the effect awake, the same hit is caught and repeated.

**Fix:** Check for a jump in `set_transport`, which still runs every block while the effect rests, or keep `next_q` moving there.

### - [x] 1446. Grain Stream's Grain Random control does next to nothing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. Grain Random draws one factor for each grain, moving the next one by up to a whole gap; as many grains to the second as before. Grain Stream's recorded sound re-recorded
- **To verify:** `grain::tests::grain_random_scatters_the_grains`

`src/grain.rs:1236`: A new random factor is drawn for every audio sample and added into `due`, so thousands of draws average out before each grain and the gaps stay almost even. Example: Grain 20 Hz at 48 kHz, Grain Random 100 %: about 2,400 independent draws go into each gap, so the gap varies by only about 1.2 % (1/sqrt(3)/sqrt(2400)). The grains should be scattered irregularly but still sound as a steady pulse. The control sweep passes because any tiny difference counts.

**Fix:** Draw one random factor per grain, when the grain is spawned, and keep it in the voice until the next one.

### - [x] 1447. Pitch Correct makes low voices warble at high sample rates (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. Pitch Correct's window is as long in time at every rate above 48 kHz (`win`), and its lines, latency and tail with it; at 48 kHz and below it sounds as it did. Looked at the other fixed windows (Spectral effects, Granular Delay): they follow the rate
- **To verify:** `effect_tests::a_low_voice_is_corrected_steadily_at_every_rate`

`src/fx4.rs:1717`: Its pitch-shift window `PC_WIN` is a fixed 1,400 samples: 29 ms at 48 kHz, but 14.6 ms at 96 kHz and 7.3 ms at 192 kHz, which is less than one period of a low voice. #46 made only the pitch analysis follow the rate. Example: A 96 kHz Set, or a 48 kHz Set with Hi-Quality on, and a bass voice at 82 Hz: one period is 1,170 samples, and the two read heads sit 700 samples apart, about half a period, so they partly cancel at every crossfade. The corrected note flutters, while the same settings at 48 kHz sound steady.

**Fix:** Scale the window with the sample rate in `prepare`, and with it the ring sizes, `latency` and `tail_samples`.

### - [x] 1448. Synced devices set to 1 Bar or 2 Bars drift against the bar in any time signature but 4/4 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. one place, `fx::Bars`, gives the bar where the song is, its signature changes too, and every synced device takes "1 Bar" and up from it: Tempo Echo (and its picture), Auto Filter, Pump, Granular Delay, Stutter Repeat, Grain Studio's LFO, the LFO and Shaper modulators, and the timed MIDI effects, in racks too; Stacks takes the clip's bar. In 4/4 all sound as they did. The synced LFO and Shaper also went by the session clock, which stands off the bars once the playhead was moved: they go by the song's position now
- **To verify:** `effect_tests::synced_bars_are_the_sets_bars`, `playback_tests::modulators_and_midi_effects_keep_to_the_bar`, `clippanel::edge_tests::stacks_writes_a_chord_a_bar`, `grain::tests::the_grain_lfo_follows_the_bar`

`src/fx.rs:22`: `SYNC_BEATS` counts them as 4 and 8 beats whatever the signature, for Tempo Echo, Auto Filter, Pump, Granular Delay, the LFOs and the synced MIDI effects. Stutter Repeat's own tables (`src/fx3.rs:611` and 613) and the Stacks generator (`src/transform.rs:512`) do the same. Example: A 3/4 Set with Stutter Repeat at its default Interval of 1 Bar: the repeats come at beats 0, 4, 8 and 12, so they fall on beat 1, then 2, then 3 of successive bars. A Pump at 1 Bar ducks at the same wrong places.

**Fix:** Take the bar's length from the transport's numerator and denominator for the bar choices, and its phase from `bar_start`, as clip launching does.

### - [x] 1449. With dense grains, notes already sounding jump in level whenever another note starts or ends (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. the overlap a voice's level counts on goes over to its new value as the grains do, over their own length
- **To verify:** `grain::tests::dense_grains_keep_their_level_as_notes_come_and_go`

`src/grain.rs:1281`: The level is divided by sqrt(min(rate x size, share)), and `share` (256 / sounding voices) changes at once, while the voice's grains made under the old share play on. Example: Grain Player, Density 200 Hz, Grain Size 1000 ms: one held note is divided by sqrt(200). A second note makes the share 128, so the first note's roughly 200 live grains are divided by sqrt(128), a sudden step of about +1.9 dB. When the second note ends, the level steps down again. Grain Cloud at 100 Hz and 500 ms does the same from the sixth note on.

**Fix:** Normalise by the voice's real or smoothed overlap, or glide the divisor over about a grain's length.

### - [x] 1450. With all 32 Drum Sampler Kit voices sounding, a new hit can cut off one that has only just started, while older tails ring on (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. the kit picks its voice with `inst::Ages`, and the hit that makes room fades out on one of 8 voices kept for that
- **To verify:** `effect_tests::a_full_kit_lets_the_oldest_hit_go`

`src/fx.rs:1388`: `note_on` steals by a round-robin counter that knows nothing of when each voice began, as free slots are filled without moving it. Example: A busy pattern with long cymbals keeps 31 voices ringing. A kick takes the one free slot, which happens to be next + 1. A snare on the same step finds no free slot, advances `next` to that slot and replaces the kick before it is heard.

**Fix:** Pick the voice with `crate::inst::Ages`, as the other instruments do since #833, and fade the stolen voice as `cut_at` does.

### - [x] 1451. The Drum Sampler Kit ignores All Sound Off (CC 120) and All Notes Off (CC 123) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. the kit and the One-Shot Sampler end their hits with a short fade on CC 120 and 123. Looked at every instrument: the others take both already
- **To verify:** `effect_tests::a_panic_ends_the_samplers_hits`

`src/fx.rs:1273`: `KitPlayer` has no `midi` method and the trait's default does nothing; the One-Shot Sampler (`src/drumsamp.rs`) has none either. #513 fixed this for the six drum synths only. Example: A controller's panic button sends CC 120 while a long crash or loop plays from a kit pad. The synths go silent, but the pad's sample plays to its end.

**Fix:** Add a `midi` method that handles 120 and 123 as `DrumSynth` does.

### - [x] 1452. Notes played while Cycle Blend's sample is still being analysed are lost, even if they are still held when it is ready (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. notes start and stop in Cycle Blend while no sample is ready (`CycleBlend::key`, one place for both), so one still held sounds once it is analysed
- **To verify:** `effect_tests::a_held_note_waits_for_cycle_blends_sample`

`src/cycleblend.rs:708`: With no usable source, `process` handles only the note-offs and then clears the queue. The granular instruments start such notes, so a held one sounds once the sample arrives. Example: A Set with a Cycle Blend device is opened, or a sample is loaded, and a long pad note starts while the background analysis runs. The analysis finishes a moment later, but the note stays silent for its whole length.

**Fix:** Start voices for the note-ons in that branch too, as `Granular::pass_events_unplayed` does.

### - [x] 1453. Multi Drive's Rectify shape makes a thump whenever the effect starts, even with nothing coming in (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:25 UTC. each stage's resting level is left out before its filter, so silence stays silence whenever the effect starts or its shape is changed; the curve itself is as it was. Looked at the other shapers with an offset (Pedal, Tube Drive, Record Wear): they are 0 at rest. Multi Drive's recorded sound re-recorded
- **To verify:** `effect_tests::a_rectifier_starts_without_a_thump`

`src/fx4.rs:813`: Rectify turns silence into a constant -0.5, and the DC blocker starts from 0, so it lets that first step through and takes some 16 ms to pull it back. #129 removed only the lasting offset. Example: Shape 1 set to Rectify, everything else at its default: a new instance (an export, or the device switched off and on) gives about -0.28 at the output in its first moments with silent input, a low thump at about -11 dBFS at the start of the file.

**Fix:** Give 0 for silence (leave out the -0.5, since the DC blocker takes out the offset anyway), or start the DC blocker at the shape's resting value.
