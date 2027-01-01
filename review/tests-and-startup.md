# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(119).md`](../ISSUES(119).md).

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

### - [ ] 1733. Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/scriptview.rs:1228`: Example: Script tests pinned to one core with 4 test threads and nothing else on it: failed in 1 of 9 runs, with running: true in the answer.

**Fix:** In the tests, run finish(&mut app) and read script_output before checking the result.

### - [ ] 1734. The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/scriptview.rs:977`: Example: One core shared with 3 to 10 busy loops: slices of 318, 407 and 433 ms failed the first (1 of 6 runs, then every run); 234 ms failed the second in 3 of 3 runs.

**Fix:** Measure the thread's processor time, or take the fastest of several slices.

### - [ ] 1735. Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/scriptview.rs:1243`: Example: One core shared with 10 busy loops and 16 test threads: 'The script ran out of time (it may run 10 s)'.

**Fix:** Give these tests a longer limit or a shorter loop.

### - [ ] 1741. `a_take_begun_while_playing_keeps_what_was_played` passes with `p.count_in.is_some()` taken out of `played_on` (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/recording_tests.rs:1`: Example: The check is lost in a later change: a take begun 80 ms after a count-in starts at beat 3.88 instead of 4 and holds what was played in the count-in. No test says so.

**Fix:** Add Record pressed just after a count-in's end with a track at -100 ms.

### - [ ] 1742. `a_looped_note_sounds_on_behind_effects_that_move_it` passes with `again_after_its_off` taken out of MIDI Echo (src/engine.rs:2362) (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/held_tests.rs:1`: Example: The line is lost in a later change and an echo's late note-off ends the echo of the next pass; no test says so.

**Fix:** Add MIDI Echo with a note as long as its loop.

### - [ ] 1743. `a_clock_in_bunches_is_followed` passes with the longer count for bunched clocks (`if bunched { 49 } else { 25 }`) taken out (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/midi_in.rs:1`: Example: The longer count is lost in a later change and the tempo followed from a bunched clock wavers more at the start; no test says so.

**Fix:** Check how steady the tempo is from the second beat on, or drop the longer count.

### - [ ] 1744. `a_move_is_written_where_it_is_heard` passes with `write_rides` back at the transport's own place, and no test covers the locator (`App::locator_beat`, src/app.rs): only `ride_frame` is held (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/ride.rs:141`: Example: Someone puts `self.rv.beat` back in `write_rides` or `locator_beat`: every test passes, and a control clicked once during playback, or a locator, lies the wait late again.

**Fix:** Add to it one move made and let go within a frame, and a locator set there, with the 100 ms wait.

### - [ ] 1745. `a_plug_in_is_found_without_a_scan` calls `reach`, not `create`: it passes with `reach_here(id)?` taken out of `create`, and no test loads one real bundle through `know` (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/plugins.rs:983`: Example: The call is lost from `create` in a later change: all tests pass and the first plug-in used loads every installed one again, with the window frozen.

**Fix:** A test through `create` with a stand-in host, or a tiny CLAP plug-in built for the tests.

### - [ ] 1748. Each run of the tests leaves empty files in the temp folder for good: 19 single-*.lock on Windows, 16 and some 15 ablecraft-test-*.sock on Linux (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/single.rs:408`: Example: After many runs the temp folder holds hundreds of empty files. Nothing breaks.

**Fix:** Let those tests use a TestDir for the lock and the socket.

### - [ ] 1749. The Sample End test still takes NaN for silence (f32::max over the device's own output), as do some silence checks on the engine's output, though #1652's Fixed line says all such tests were changed (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/engine.rs:12120`: Example: A sampler giving NaN after its sample end passes the test that it stops.

**Fix:** Use test_util::largest there too.
