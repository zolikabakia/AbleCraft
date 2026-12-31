# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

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

### - [x] 1497. #1484's test doesn't drag the Start flag on the note editor's ruler (src/detail.rs:2086), which has its own limit (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)
- **Fixed:** 2026-12-31 10:27 UTC. The test drags the ruler's own Start flag, with End before and past the loop's end
- **To verify:** `view_tests::the_start_flag_stops_at_the_end_not_at_the_loop`

`src/clippanel.rs:1551`: The code is right. Example: The ruler's limit goes back to the loop's length and no test tells.

**Fix:** Add a drag of pr_start_mk with End before and past the loop's end.

### - [x] 1564. `--export` can still write a file with a plug-in's part missing, say "exported ..." and end with code 0 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. An export names every switched-on device that isn't in it, and `--export` fails on it; with `--skip-missing` it only says so. The window's and an assistant's exports say it too
- **To verify:** `cli_tests::an_export_names_the_plug_in_that_didnt_load`

`src/main.rs:333`: The check only compares plug-in ids with the saved list of the last scan, or skips itself when ABLECRAFT_NO_PLUGIN_SCAN is set. A plug-in that then can't be made is dropped by `let Some(p) = crate::fx::create(&d.kind) else { continue }` (src/engine.rs:6279) and never reaches `Exported::trouble`. Example: A VST3 synth was uninstalled (or its licence or file broke) after the last plug-in scan, so plugin-list.json still names it. `ablecraft --export mix.wav song.ablecraft` passes the check, `create` returns an error and the device is skipped. mix.wav has that track silent, and the program prints "exported ..." with exit code 0. The same happens with ABLECRAFT_NO_PLUGIN_SCAN=1, where `plugins_not_installed` returns an empty list.

**Fix:** Have the offline render report every switched-on device of the Set that has no running device, in `render_troubles`, so `made_whole` fails on it.

### - [x] 1565. On a computer where no plug-in scan has been saved yet, `--export` refuses a Set and says its plug-ins are not installed although they are (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. With no scan saved, `--export` of a Set with plug-ins waits for the first scan (10 minutes at most, then an error)
- **To verify:** `plugins::tests::the_first_scan_can_be_waited_for`, `cli_tests::an_export_names_the_plug_in_that_didnt_load`; on a fresh computer: docs/TRY-OUTS.md

`src/main.rs:333`: `plugins_not_installed` asks `first_scan_running()` before it calls `plugins::list()`. That first `list()` call starts the scan in the background and returns an empty list, so every hosted plug-in counts as missing. Example: Fresh install or a render machine with no plugin-list.json, and a Set that uses an installed VST3. `ablecraft --export mix.wav song.ablecraft` fails with "plug-in not installed: ...". With `--skip-missing` the scan is still running, so `plugins::create` returns WAITING_FOR_SCAN and the installed plug-in is left out of the file.

**Fix:** Before the check in `export_set`, scan on this thread, or start the scan and wait for it to end, when there is no saved list.

### - [x] 1566. `--export` can't export a Live Set, although the command line accepts one and the manual's table says an .als opens too (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. `--export` opens a Live Set as the window does and prints what was left out. An assistant's open_set didn't say it either: it does now
- **To verify:** `cli_tests::an_export_takes_a_live_set`

`src/main.rs:327`: `export_set` always calls `app::load_set`, which reads the file as AbleCraft's JSON text. The window (`load_opened`) and the MCP server (src/mcp.rs:405) both check `is_live_set` first. Example: `ablecraft --export mix.wav Song.als`: the gzip-compressed file isn't UTF-8, so it ends with "export failed: Could not open ...: not a text file" and code 1. The same file opens in the window.

**Fix:** Use `als::load_als` when `is_live_set(p)`, and print what the import left out.

### - [x] 1567. `--export` refuses a Set for samples the export would never play (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. Only samples of the arrangement's switched-on clips and of the devices are asked for: no takes, Session clips or frozen originals
- **To verify:** `cli_tests::an_export_misses_only_what_would_play`

`src/main.rs:332`: `samples_missing` goes through `Song::audio_refs`, which includes unused take lanes, Session slots and the kept original of a frozen track, while the export renders only the arrangement. Example: A track is frozen, its render is there, and the original loop was moved away since. `ablecraft --export mix.wav song.ablecraft` stops with "sample not found: loop.wav" and writes nothing, although the mix would be complete. An old take whose file is gone does the same.

**Fix:** For the export, count only samples of arrangement clips and of the devices on the tracks as they play, and leave out `takes`, `slots` and `frozen`.
