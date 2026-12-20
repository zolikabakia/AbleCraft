# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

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

### - [x] 697. #168's timing test can pass with the slow tag search put back (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)
- **Fixed:** 2026-12-20 18:53 UTC, on top of commit 6f4d6ce1. browser::tag_filter_tests::many_tags_on_many_rows_stay_quick times group_tags (the groups' tag lists, #168's second half) for 30,000 rows against one plain pass over the same rows' tags timed beside it (best of five each), and asks for under 100 passes, instead of an absolute 300 ms (two sizes timed against each other were tried first and were too close under the full suite's load)
- **To verify:** the test itself, with the old per-row search put back in group_tags: it fails at 270 to 420 passes (passes at about 3 with the fix, measured here; the full suite passed twice with it)

`src/browser.rs:2213`: `many_tags_on_many_rows_stay_quick` allows 300 ms; the fixed code takes about 20 ms and the old per-row search 370 ms (FIXED.md's row for #168), only about 20 % over the limit. On a machine about a quarter faster, or with a better optimiser, the test passes with the bug back, so it no longer proves #168's second half.

**Fix:** Lower the limit to about 100 ms, or compare the time for 10,000 rows with 30,000 rows (linear against quadratic) instead of an absolute limit.

### - [x] 731. In a linked git worktree, new commits don't update the version the program shows (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:06 UTC, commit `156ab2cb` (medium review of part 7, files as they stand, asked for one part at a time (the engine.rs test modules read in part))
- **Fixed:** 2026-12-20 18:41 UTC, on top of commit ffd1d292. build.rs watches HEAD in the worktree's own git folder and refs/heads and packed-refs in the shared one (git rev-parse --git-common-dir), so a commit in a linked worktree runs it again and the version shown follows; in a normal checkout both are the same folder (version 0.3.268 as tools/version.sh)
- **To verify:** packaging_tests::the_version_follows_commits_in_a_worktree (fails on the old build.rs); by hand: in a linked worktree, commit and rebuild, and --version shows the new count

`build.rs:34`: `version()` watches HEAD, refs/heads and packed-refs under `git rev-parse --absolute-git-dir`; in a worktree that is `.git/worktrees/<name>`, whose HEAD is a symbolic ref that doesn't change on commit, while the branch refs and packed-refs live in the common dir, which isn't watched. Example: build in a worktree under ../AbleCraft-build/, commit or pull there, rebuild: build.rs doesn't rerun, and --version and the About box keep the old commit count.

**Fix:** Watch HEAD in the absolute git dir, and refs/heads and packed-refs under `git rev-parse --git-common-dir`.
