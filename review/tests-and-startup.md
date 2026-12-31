# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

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

### - [x] 1321. The test note_copy_drag_tests::a_copy_drag_back_to_its_start_leaves_no_copies failed once in the whole suite with a Linux build running beside it, and could not be made to fail again (two more whole runs, 40 runs alone, 480 runs 40 at a time) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:14 UTC, commit `fd7e4dc7` (Cycle 15 second validation and GitHub build 52865857142)
- **Fixed:** 2026-12-31 02:43 UTC. Cause found: where the middle button was pressed was kept once for the whole program, by window only, so another test (the Arrangement's scrolling, at the same moment and in the same place) panned this test's note editor. It is now kept with the window's own egui context. A failure of this test now also says the last notes and where the view was
- **To verify:** `detail::note_copy_drag_tests::a_pan_in_another_window_moves_no_notes_here`

`src/detail.rs:3637`: Example: The assertion that 128 notes are left after a Ctrl+drag back to its start fails now and then; on GitHub that would stop a release.

**Fix:** Find what it shares with other tests or the clock, starting with a print of the notes and the drag when it fails. Not caused by the commits checked here as far as reading shows: they do not touch src/detail.rs.

### - [x] 1396. `--export` of a Set whose samples can't be found writes a file with those tracks silent, says "exported ..." and ends with exit code 0 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:43 UTC. An export names every sample and plug-in it hasn't got, writes nothing and ends with exit code 1; `--skip-missing` exports without them. `open_set` over MCP says the same names. `docs/README.md` and the usage text tell of the option
- **To verify:** `cli_tests::an_export_names_the_samples_it_hasnt_got`

`src/main.rs:438`: `app::load_set` reports missing audio only with `log::warn!` (src/app.rs:8655), and only the first file, and an export run never starts the log, so the warning goes nowhere. Example: A Set is copied to another computer without its `drums.wav`, then `ablecraft --export mix.wav song.ablecraft` runs in a script: `mix.wav` has no drums, the output says it was exported, the exit code is 0, and nothing names the missing file.

**Fix:** Have the export print every sample that didn't load to stderr, and end with an error code or ask for an option to go on without them.

### - [x] 1397. Several Sets named on the command line: all but the first are dropped without a word when the program starts beside another copy (`--arrangement`, `--control`) or with `ABLECRAFT_MULTI` set (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:43 UTC. The Sets that were named but not opened are said in the window's status line, at the start and when a running AbleCraft is handed several. A `.als` named at the start, which was refused, opens too
- **To verify:** `cli_tests::sets_that_dont_open_are_said`, `import_tests::a_hand_over_of_several_sets_says_what_stayed_out`

`src/main.rs:517`: The message is printed only for `--screenshot`, although the comment here says the others are "said, not silently dropped". Example: `ablecraft --arrangement a.craft b.craft` with a copy already open: a window opens with `a.craft`, `sets.first()` discards `b.craft`, and nothing on screen or on stderr says it was not opened.

**Fix:** Say it on every path that opens a window whenever `sets.len() > 1`, not only when `screenshot.is_some()`.
