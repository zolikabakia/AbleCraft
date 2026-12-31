# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(89).md`](../ISSUES(89).md).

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

### - [ ] 1579. No test covers Capture MIDI and the keys still held at Stop going by the place that is heard (src/app.rs:2687, 4676): with either put back to the transport's own place all recording and capture tests pass (Low)

- **Status:** Open
- **Found:** 2026-12-31 13:24 UTC, commit `8729c07d` (Cycle 18 follow-up validation)

`src/recording_tests.rs:570`: The code is right. Example: A later change puts one of them back and captured notes lie 100 ms late, unnoticed by the tests.

**Fix:** Add both, with a track at -100 ms, to `takes_land_where_they_were_played`.

### - [ ] 1591. `--export` still refuses a Set because of samples or plug-ins on a muted track, or on a muted rack chain, that the file would never contain (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/missing.rs:89`: `in_mix` drops switched-off clips and devices but never looks at `mute`, although the engine's `mix_out` gives a muted track no output and no sends. Clips outside the loop also count with `--loop`. Example: A Set has an old idea track muted with its Track Activator, and that track's loop.wav is no longer on disk. `ablecraft --export out.wav Song.ablecraft` ends with 'export failed: the Set uses what isn't here ... sample not found: loop.wav', though the export would be identical without it. This is the same refusal #1567 removed for switched-off clips and devices.

**Fix:** Leave out muted tracks and chains, unless another track's sidechain or input takes its sound from them, and pass the export range so clips outside it are skipped.
