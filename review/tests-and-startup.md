# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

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

### - [x] 938. The torture run still builds device chains the app can't make (#867 again: its fix covers `edit` only) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 14:13 UTC. As the researched solution, the app's own rules instead of a copy: every fuzz insert (`edit` case 4, `torture_edit` cases 4 and 7|8 on tracks, returns and Main) goes through `Track::put_device` (refusals ignored, as the app refuses) and device moves (`torture_edit` 2|3) through the new `Track::move_device`, which keeps the chain order `Device::chain_rank` gives; `place_for` is gone, the UI's `can_move` uses the same rank, and `place_device` now calls `put_device` instead of repeating its rules (src/stress.rs, src/model.rs, src/detail.rs, src/app.rs).
- **To verify:** `stress::tests::the_fuzz_puts_devices_only_where_the_app_lets_them_go`, widened: 400 seeds of `edit` and 400 of `torture_edit`, `assert_chains_the_app_could_make` after every step (tracks, returns, Main; order MIDI effects - instrument - audio effects); checked to fail on the old fuzz (torture seed 0: an audio effect before the instrument).

`src/stress.rs:524`: torture cases 2|3, 4 and 7|8 move or insert devices at any index (instrument after effects, effect before the instrument).

**Fix:** Route torture edits through `place_for` (and an in-chain move check); run the #867 test on torture_edit too.

### - [ ] 980. A partial golden re-record (ABLECRAFT_WRITE_GOLDEN_ONLY) skips the check that refuses silent or pass-through recordings (Medium)

- **Status:** Open
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)

`src/golden.rs:268`: Only the full ABLECRAFT_WRITE_GOLDEN=1 path runs the 'silent, or the input as it came' guard (#89, #181); the ONLY path writes `now[k]` unchecked. A device moved onto craft-libs that came out silent from a wrong mapping would be recorded as golden and pass forever.

**Fix:** Apply the same empty/passed_along check (honouring MAY_CHECK_NOTHING and passes_sound_along) per key in the ONLY branch. And check the devices re-recorded in the CraftLibs job (Phaser, Flanger, Expander/Gate, Maximizer, Ring Mod, Signal Generator, Gain, Dither, Invert, EQ 1-Band) against the guard now. Test: an ONLY run of a silent device fails.
