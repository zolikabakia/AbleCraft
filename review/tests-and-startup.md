# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(98).md`](../ISSUES(98).md).

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 439. The command-line modes can hang on exit after loading a hosted plug-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. `--export`, `--mcp`, `--make-demo`, `--make-demo3`, `--stress`, `--profile` and `--bench` end through `plugins::finish`, which releases the hosts and ends without the DLL detach when a plug-in was loaded.

`src/main.rs:150`: `--export`, `--mcp`, `--stress`, `--profile` and `--bench` return (or `exit`) before `plugins::shutdown_hosting()` / `finish_without_teardown()`, which the comment at :305 says are needed because some plug-ins deadlock in their DLL detach code. `ablecraft song.ablecraft --export out.wav` on a Set with such a VST3 renders the file and then never exits.

**Fix:** run the same shutdown, and `finish_without_teardown` when `hosted_loaded()`, before every early return.

### - [x] 687. `--bench`, `--profile` or `--stress` followed by a Set name writes the report over the Set (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 7, tests and the rest)
- **Fixed:** 2026-12-18 07:46 UTC, on top of commit `dec66370`. `report_name` in `src/main.rs` takes a report name for these three modes only if it ends in `.md` or `.txt`; anything else (`a.ablecraft`, `song.als`, a Set after a report name) is refused with an error before any file is touched.
- **To verify:** `cli_tests::options_that_dont_apply_are_refused` (`cargo test --bin ablecraft cli_tests`) refuses `a.ablecraft`, `song.als` and `r.md a.ablecraft` for each mode and accepts `r.md`, `R.TXT` and no name; the builder saw it fail with the check turned off.

`src/main.rs:184`: The report path of these modes is optional and takes the next argument that isn't an option, and `write_report` calls `std::fs::write` on it unchecked; the test at line 680 even accepts `p(["--profile", "a.ablecraft"])`. Example: `ablecraft --profile "My Song.ablecraft"` replaces the Set with the device profile and prints 'written to My Song.ablecraft'.

**Fix:** Refuse a report path ending in `.ablecraft` or naming an existing Set (or ask for `.md`), and make the test expect an error.

### - [ ] 688. Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 7, tests and the rest)

`src/main.rs:270`: `start_logging()` (console::install -> set_files -> attach_dir) runs for every Window-mode launch before `single::claim`, so a launch that only hands its Sets over (returning at line 432) rotates the logs; `--mcp` does the same when it only bridges (lines 300-302). The comment at 268-269 rules this out for --version and --export only. Example: logs on, AbleCraft running, double-click two .ablecraft files: ablecraft.log moves to .1 and .2, and a crashed run's log can be dropped.

**Fix:** Start logging only after `single::claim` returns First or Beside, and for Mode::Mcp only when it serves on its own.

### - [ ] 697. #168's timing test can pass with the slow tag search put back (Low)

- **Status:** Open
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)

`src/browser.rs:2213`: `many_tags_on_many_rows_stay_quick` allows 300 ms; the fixed code takes about 20 ms and the old per-row search 370 ms (FIXED.md's row for #168), only about 20 % over the limit. On a machine about a quarter faster, or with a better optimiser, the test passes with the bug back, so it no longer proves #168's second half.

**Fix:** Lower the limit to about 100 ms, or compare the time for 10,000 rows with 30,000 rows (linear against quadratic) instead of an absolute limit.
