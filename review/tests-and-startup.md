# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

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

### - [x] 1302. The full test run can fail at random because two tests write to the program-wide tuning table while other tests render with it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:16 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:44 UTC. Nothing writes the program-wide tuning table any more: `engine.rs` gives every track the table it plays in (its own, or this engine's Set's), read as the track renders, so two engines side by side never hear each other's scale. Found on the way: a dialog's room for its content was shared the same way and made a settings test fail at random; it is kept per window thread now
- **To verify:** `each_engine_plays_in_its_own_sets_tuning`, `a_track_plays_in_its_own_tuning` (engine.rs), `a_dialogs_place_is_its_own_windows` (craftdlg.rs)

`src/engine.rs:12090`: `a_sync_puts_the_sets_tuning_in_force` puts a seven-step scale into `soundcraft_dsp`'s global `TUNE`, which instruments read as they play. `a_track_plays_in_its_own_tuning` (line 12056) resets the same table and then asserts exact values from it. Example: `cargo test` runs `the_demo_set_renders_as_recorded` beside `a_sync_puts_the_sets_tuning_in_force`. The export syncs its own equal temperament, the other test then stores the seven-step table, and notes playing at that moment are read hundreds of cents off, so the golden comparison fails with nothing changed. In the same way `assert_eq!(tune_cents(64), 0.0)` fails when the other test's sync lands between the reset and the assertion.

**Fix:** Make the table thread-local or per-engine in test builds, or hold one shared lock in these two tests and in every test that compares a render's sound (the golden tests, `sharing_tracks_out_sounds_the_same`, `groups_sidechains_and_routing_share_out_and_sound_the_same`).

### - [x] 1303. AbleCraft crashes at startup when any argument isn't valid Unicode (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:16 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:44 UTC. `main` reads `args_os` and `parse_args` keeps a Set's name as the system gives it; an option or an option's value that isn't text is a normal error with the usage
- **To verify:** `a_name_that_isnt_text_is_no_crash` (main.rs)

`src/main.rs:358`: `main` reads the command line with `std::env::args()`, which panics on such an argument, and this happens before logging and the crash log are set up. Example: On Linux, a Set whose file name holds a Latin-1 byte (`caf\xe9.ablecraft`, from an old disk or ZIP) is double-clicked. The desktop entry passes the raw path with `%f`, `args()` panics, and no window or message appears.

**Fix:** Read `std::env::args_os()`, keep Set names as `PathBuf` from the `OsString`, and give a normal error for options that aren't Unicode (`ablecraft-cli` already uses `args_os`).

### - [x] 1304. The PDF manual prints a question mark where the text names the ▶ button (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:16 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:44 UTC. `encode` in `manual_pdf.rs` spells the ▶ as `>`
- **To verify:** `every_character_of_the_manual_is_spelt` (manual_pdf.rs)

`src/manual_pdf.rs:94`: `encode` turns every character outside Windows-1252 that it has no spelling for into `?`, and `docs/02-interface.md:82` uses `▶`. Example: Help > Read the AbleCraft Manual > Save as PDF, or `ablecraft --docs DIR`: the chapter The Window reads "The ? beside a saved script opens and runs it."

**Fix:** Spell out `▶` (for example as `Run` or `>`) in `encode`, and add a test that no chapter or the Device Reference holds a character that falls through to `?`.
