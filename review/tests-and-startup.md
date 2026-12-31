# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

### - [ ] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `f7375684`): the plug-in half is proven by `plugins::tests::the_quick_exit_keeps_its_code_and_flushes_output` (fails with the stdout flush taken out, and with the exit code back to 0). Not provable here: the log flush (craft_platform's logger is unbuffered, so nothing is lost anyway) and main.rs's `log::error!` + `finish(1)` when the window can't start with a plug-in loaded: a by-hand try on a machine where the renderer fails.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 688. Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 7, tests and the rest)
- **Fixed:** 2026-12-20 19:12 UTC, on top of commit 198319f3. A window launch starts the file log only after the single-instance claim (when it opens a window: first or beside), so a launch that hands its Sets to the running copy returns without turning the logs over; --mcp starts it only when it serves on its own, not as a bridge (logs_from_the_start decides the early start)
- **To verify:** cli_tests::only_runs_of_their_own_turn_the_logs_over (fails with the old early start for the window and --mcp); by hand with logs on: AbleCraft running, double-click a .ablecraft file, and ablecraft.log is not moved to .1

`src/main.rs:270`: `start_logging()` (console::install -> set_files -> attach_dir) runs for every Window-mode launch before `single::claim`, so a launch that only hands its Sets over (returning at line 432) rotates the logs; `--mcp` does the same when it only bridges (lines 300-302). The comment at 268-269 rules this out for --version and --export only. Example: logs on, AbleCraft running, double-click two .ablecraft files: ablecraft.log moves to .1 and .2, and a crashed run's log can be dropped.

**Fix:** Start logging only after `single::claim` returns First or Beside, and for Mode::Mcp only when it serves on its own.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the helper is proven (removing `Mode::Window | Mode::Mcp(_)` from `logs_from_the_start` fails the test), but the later `start_logging()` calls in `main()` are not covered by any test; the by-hand check with logs on is still needed.

### - [x] 1418. The two tests of #1368 say they show the Speaker Cabinet's Far microphone losing its bounce at 96 kHz, but both pass with its tail_samples taken out: the filters ring past the bounce, so the effect was never rested early for any sound one can hear (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)
- **Fixed:** 2026-12-31 05:56 UTC. the tests play a very quiet click (0.0001) as well: with the Far microphone's wait taken out they fail. The same click through every effect showed the Vocoder rested before its quietest sound too: it waits a cycle of its carrier now
- **To verify:** `effect_tests::no_effect_rests_before_its_sound_is_out` (every effect, a loud and a very quiet click) and `a_late_repeat_is_heard_on_a_track`

`src/effect_tests.rs:365`: Example: Someone removes SpeakerCab::tail_samples and no test tells.

**Fix:** Take the Far microphone out of the tests' and tail_samples' wording, or give the test a very quiet click (0.0001 at 96 kHz), which does lose its sound.

### - [x] 1486. The stress test reports "No problems" for an export full of NaN or infinite samples, or one whose device crashed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:25 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:56 UTC. an export says which devices crashed or gave broken sound, and how many samples of the mix were no number (`engine::Exported`); the stress test refuses those, and a peak above 120 dB
- **To verify:** `stress::tests::a_broken_export_is_a_problem` (a crash, NaN, a peak of 180 dB, past any number)

`src/stress.rs:698`: `run_export` tests `peak.is_nan()`, which can never be true: `export_by` finds the peak with `f32::max`, which drops NaN, and `gain_to_db` turns NaN into the lowest level and infinity into `f32::MAX`. Nothing checks `engine::faults` for the export's engine either. Example: A device gives NaN only when rendering offline or at 96 kHz. The export thread writes the file, the peak comes back as the lowest level or that of the good samples, the size is over 128 bytes, and the run passes.

**Fix:** Have `export_by` report non-finite samples and crashed devices (or read the written file back here), and also refuse a non-finite or absurdly high peak.

### - [x] 1487. `ablecraft --export` says "exported ..." and ends with code 0 when a device crashed during the render and its part is missing from the file (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:25 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:56 UTC. `--export` and `--make-demo3` name the devices that crashed or gave broken sound, with their track, and end with code 1; the file is there. The same is said by Export Audio, its stems and an assistant's export; Freeze, Bounce and Consolidate, which put their render in the place of the clips, leave the track as it was and say why
- **To verify:** `cli_tests::an_export_says_what_crashed` and `app::view_tests::a_render_says_which_device_crashed` (the mix, the stems, an assistant's, Freeze, Bounce, in a rack)

`src/main.rs:342`: `engine::export_with` returns only the length and the peak, and nothing reads `engine::faults` for its engine, so `export_set` can't know; `--make-demo3` (line 510) has the same gap. Example: A synth panics on a note halfway through the song. The engine catches it and switches the synth off, so that track is silent from there on. A script calling `ablecraft --export mix.wav song.ablecraft` gets code 0 and passes the incomplete file on.

**Fix:** Have the export return the devices that crashed, then name them and end with a non-zero code.
