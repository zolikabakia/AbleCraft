# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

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

### - [x] 1029. every_kind_is_made_on_craft_libs' reverse check walks fx::all_devices(), which leaves out every NOT_OFFERED kind, so a create arm for one of those left out of KINDS is still never caught (#1017 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 07:05 UTC, commit `7482c972` (Cycle 12 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 07:11 UTC. every_kind_is_made_on_craft_libs' reverse check walks every kind there is - fx::all_devices' ids chained with fx::NOT_OFFERED (seven of KINDS are NOT_OFFERED, which all_devices leaves out) - and asserts create(id).is_some() == KINDS.contains(id). Test-only
- **To verify:** craftfx::tests::every_kind_is_made_on_craft_libs passes; with "gain" taken out of KINDS and its create arm kept it fails ('gain: made on craft-libs only when it is in KINDS') - tried 2026-12-24; full suite 1140

`src/craftfx.rs:735`: #1017's fix loops over `crate::fx::all_devices()`, which filters out `NOT_OFFERED` (src/fx.rs:1559); seven of the 13 KINDS (ring_mod, signal_generator, gain, dither, invert, eq_1band, trim) are NOT_OFFERED. Taking "gain" out of KINDS while keeping its arm in create still passes. #1017's validation dropped channel_eq, an offered kind, so it didn't catch this.

**Fix:** Walk every kind there is (`all_devices()` ids chained with `fx::NOT_OFFERED`, or soundcraft-dsp's plugins plus `fx::OWN`) and assert `create(id).is_some() == KINDS.contains(&id)`. Test: "gain" taken out of KINDS with its arm kept fails the fixed test (passes today).
