# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 904. `arpeggiate_is_bounded` fails on a slow CI runner: a 0.5 s wall-clock limit (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))
- **Fixed:** 2026-12-23 03:30 UTC. As the Fix line's looser bound: `arpeggiate_is_bounded` allows 5 s for Arpeggiate over 100,000 notes - what only a comparison of every pair (about 5 billion) could take - instead of 0.5 s, which measured the shared runner (src/clippanel.rs). Test only.
- **To verify:** `clippanel::arp_tests::arpeggiate_is_bounded` passes on every CI runner, the macOS Intel one included (it failed there at 548 ms); locally the whole test takes 0.7 s.

`src/clippanel.rs:1544`: The test times Arpeggiate over 100,000 notes and asserts under 0.5 s. On the macOS Intel CI runner at `534684f6` it took 548 ms and failed the whole Build, although nothing in Arpeggiate changed. A time limit on a shared runner measures the runner, not the code; the one-pass property (#291) is not what fails.

**Fix:** Prove the one-pass property without the clock: count the inner comparisons (a test-only counter, or measure 10,000 vs 100,000 notes and assert the time grows about tenfold, not a hundredfold), or keep a far looser bound (5 s) that only a quadratic pass could miss.

### - [ ] 938. The torture run still builds device chains the app can't make (#867 again: its fix covers `edit` only) (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/stress.rs:524`: torture cases 2|3, 4 and 7|8 move or insert devices at any index (instrument after effects, effect before the instrument).

**Fix:** Route torture edits through `place_for` (and an in-chain move check); run the #867 test on torture_edit too.
