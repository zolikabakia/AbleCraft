# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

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

### - [x] 1086. Ctrl+C in the console ends only `ablecraft-cli`, and the AbleCraft it started keeps running unseen (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. In the modes without a window, AbleCraft is put in a Windows job object that ends with the cli. (A window opened through the cli stays open: it may hold an unsaved Set.)
- **To verify:** `tests::the_child_ends_with_the_program` and `tests::it_knows_the_modes_without_a_window` (ablecraft-cli); docs/TRY-OUTS.md

`src/bin/ablecraft-cli.rs:34`: `ablecraft.exe` is a window program and attaches to the console only when it has no output handle, but the cli hands it one, so it never gets the Ctrl+C. This comes from reading the code and wasn't tried. Example: The person starts a long `ablecraft-cli --stress` or an export from cmd and presses Ctrl+C. The prompt comes back, but `ablecraft.exe` goes on using the processor and writing its file until it finishes or is ended in Task Manager.

**Fix:** Put the child in a Windows job object that ends it with the cli, or handle Ctrl+C in the cli and end the child.

### - [x] 1181. `--profile` reports the sample instruments as costing almost nothing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. The profiler gives the sample instruments a sample and the kits their pads' notes (`bench::give_sample`, now the golden test's too); `docs/device-profile.md` measured again.
- **To verify:** `bench::tests::the_profile_measures_instruments_playing`

`src/bench.rs:317`: `device_ns` creates and prepares the device but never gives it a sample, so Sampler, Drum Sampler Kit, Grain Player, Grain Cloud and the others that need one take their early return. Example: Run `ablecraft --profile`: docs/device-profile.md shows Sampler 1.0 ns and Drum Sampler Kit, Grain Player and Grain Cloud 0.1 ns per sample (0.00 % of a core), which is the cost of silence, not of playing.

**Fix:** Load a fixed test sample (as `golden::test_sample` does), fill the zones/pads and play the kit's pad notes, or list these devices as not measured.

### - [x] 1182. An empty ABLECRAFT_WRITE_GOLDEN_ONLY turns the device sound test off and it still passes (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. A value that names no device counts as unset, so the sounds are compared.
- **To verify:** `golden::only_one_rewrites_the_golden_data`

`src/golden.rs:300`: `var_os` is Some for an empty value, `record_only` finds no names and returns Ok, the file is rewritten and the test returns before comparing anything (the same trap as #91). Example: ABLECRAFT_WRITE_GOLDEN_ONLY is left set to "" or "," in a shell or CI step; a device's sound changes; `every_device_sounds_as_recorded` rewrites devices.json with its old contents and passes.

**Fix:** Treat an empty or comma-only value as unset, or fail when no device is named.
