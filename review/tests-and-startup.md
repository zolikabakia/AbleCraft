# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(90).md`](../ISSUES(90).md).

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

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

### - [x] 980. A partial golden re-record (ABLECRAFT_WRITE_GOLDEN_ONLY) skips the check that refuses silent or pass-through recordings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-23 16:30 UTC. One guard, `checking_nothing`, refuses runs that would check nothing (silent, or the input as it came, honouring MAY_CHECK_NOTHING and passes_sound_along) in the full re-record and now in the partial one too: `record_only` checks the named devices' runs first and records nothing if one fails (src/golden.rs). The devices re-recorded in the CraftLibs job all pass it (`the_recording_holds_no_run_that_checks_nothing`).
- **To verify:** `golden::a_partial_recording_refuses_a_run_that_checks_nothing` (a silent and a passed-along run named for a partial re-record: refused, nothing recorded; checked to fail without the guard) and `golden::the_recording_holds_no_run_that_checks_nothing` (the recording, the ten re-recorded CraftLibs devices included).

`src/golden.rs:268`: Only the full ABLECRAFT_WRITE_GOLDEN=1 path runs the 'silent, or the input as it came' guard (#89, #181); the ONLY path writes `now[k]` unchecked. A device moved onto craft-libs that came out silent from a wrong mapping would be recorded as golden and pass forever.

**Fix:** Apply the same empty/passed_along check (honouring MAY_CHECK_NOTHING and passes_sound_along) per key in the ONLY branch. And check the devices re-recorded in the CraftLibs job (Phaser, Flanger, Expander/Gate, Maximizer, Ring Mod, Signal Generator, Gain, Dither, Invert, EQ 1-Band) against the guard now. Test: an ONLY run of a silent device fails.
