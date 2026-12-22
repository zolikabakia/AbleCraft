# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(62).md`](../ISSUES(62).md).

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

### - [x] 820. The stress and torture runs remove and move devices without the app's cleanup, so they test Sets the app can't make (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:35 UTC, commit `293462b9` (Cycle 4 medium review, part 7)
- **Fixed:** 2026-12-22 12:08 UTC. The runs' device edits clean up as the app does: "remove a device" (`edit`), "move a device to another track" and "take an effect out" (`torture_edit`) call `model::forget_devices` with `device_uids_deep` on the track the device left, so its lanes, clip envelopes and modulator targets go; a modulator moved to another track keeps only targets on its new track (`aim_only_at`; the app has no such move, so it can't leave a far target) (`src/stress.rs`).
- **To verify:** `stress::tests::the_runs_device_edits_leave_nothing_aimed_at_a_device_gone` (400 seeds of both edit sets; fails with the cleanups off: a moved modulator still aims at a device on its old track).

`src/stress.rs:541`: `torture_edit` (a device moved to another track, an effect taken out) clears only the track's `auto` lanes, and `edit` case 6 clears nothing: clip envelopes and modulator targets pointing at the device stay behind. The app cleans these up with `model::forget_devices`. A modulator on track A targeting a Reverb that is moved to track B keeps targeting it; the run then checks a Set the app could never make, which can report a false problem or hide a real one.

**Fix:** Call `crate::model::forget_devices(track, &[uid])` wherever stress.rs removes or moves a device away (lines 241, 503-505, 542-543).

### - [x] 821. A failed torture round leaves its export threads running and deletes the folder they write into (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:35 UTC, commit `293462b9` (Cycle 4 medium review, part 7)
- **Fixed:** 2026-12-22 12:16 UTC. `torture` runs its rounds in a closure of their own and, whatever they end with, waits for every export it started (keeping the first error) before returning and letting the folder go (`src/stress.rs`). Export threads are counted while they run (test hooks: a round that fails on purpose, the run's live export count).
- **To verify:** `stress::tests::a_failed_torture_round_waits_for_its_exports` (fails with the old early return: 5 exports still running when it returns).

`src/stress.rs:756`: Each `?` in the round loop returns while `running` still holds the export threads' handles; the folder's Drop then removes the folder they write into. In `--stress`, a failure at round 500 with 8 exports running leaves them rendering while the Files section times the giant Set, so its numbers come out wrong; on Windows remove_dir_all fails on the open files and leaves ablecraft-torture-* in the temp folder.

**Fix:** Always join the running exports before returning (run the rounds in an inner function and join afterwards), then drop the folder.
