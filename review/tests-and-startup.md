# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(57).md`](../ISSUES(57).md).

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

### - [x] 1567. `--export` refuses a Set for samples the export would never play (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), partial:** Test `cli_tests::an_export_misses_only_what_would_play` fails with every sample asked for, and with switched-off clips asked for; the real program agrees for takes, Session clips and frozen originals. But a switched-off device still holds the export up, though it never plays: a Sampler that is off with a missing file gives `sample not found` and code 1 (src/missing.rs:74), and so does a plug-in that is off and not installed once a scan is saved (`not_installed_in`, src/missing.rs:48; the test runs without scanning and can't see it). Fix: leave out devices with `on` false, and what is inside a rack that is off, in both, for the export only
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. Only samples of the arrangement's switched-on clips and of the devices are asked for: no takes, Session clips or frozen originals
- **Fixed again:** 2026-12-31 12:20 UTC. Devices that are off, and what is in a rack that is off, are left out of what the export asks for: samples, plug-ins, and the wait for the plug-in scan (`missing::in_mix`)
- **To verify:** `cli_tests::an_export_misses_only_what_would_play`; for the rest: `cli_tests::an_export_misses_only_what_would_play`, `missing::tests::what_is_missing_is_named`

`src/main.rs:332`: `samples_missing` goes through `Song::audio_refs`, which includes unused take lanes, Session slots and the kept original of a frozen track, while the export renders only the arrangement. Example: A track is frozen, its render is there, and the original loop was moved away since. `ablecraft --export mix.wav song.ablecraft` stops with "sample not found: loop.wav" and writes nothing, although the mix would be complete. An old take whose file is gone does the same.

**Fix:** For the export, count only samples of arrangement clips and of the devices on the tracks as they play, and leave out `takes`, `slots` and `frozen`.

### - [x] 1576. Six tests of cycle 18's fixes leave out a part that could break unnoticed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 11:40 UTC, commit `a087c587` (Cycle 18 validation)
- **Fixed:** 2026-12-31 12:20 UTC. All six tests check their left-out part now; each was seen to fail with it taken out
- **To verify:** the six tests named below: `a_note_off_ends_only_its_own_note`, `midi_ports_kept_with_their_numbers_are_found_again`, `a_clip_past_a_signature_change_counts_in_that_one`, `pasting_while_it_plays_plays_on`, `the_written_showcase_finds_its_loop`, `a_shift_block_stays_on_its_slots`

`src/note_tests.rs:717`: The code is right in all six. Example: A later change takes one of these parts out and every test still passes.

**Fix:** Strengthen each test as written here and see it fail with its part taken out. (1) `src/note_tests.rs:717`: `a_note_off_ends_only_its_own_note` still passes when `deliver_notes` (src/engine.rs:698) sends on a note-off that matches no note. Fix: also let the live key go first and check that the clip's note in the other velocity zone sounds on. (2) `src/model.rs:3232`: No test covers the old MIDI To names in a frozen track's kept original (#1522): leaving the conversion out passes. Fix: add a frozen track to the Set in `midi_ports_kept_with_their_numbers_are_found_again`. (3) `src/detail.rs:1298`: No test covers the grid in the clip's own signature for the clip envelopes and for MPE (src/mpe.rs:38) (#1563): leaving either out passes. Fix: check both grids in `a_clip_past_a_signature_change_counts_in_that_one`. (4) `src/session.rs:1887`: No test covers Select Track Content while the song plays (#1557): the jump put back there passes. Fix: add it to `pasting_while_it_plays_plays_on`. (5) `src/song_edit_tests.rs:459`: `the_written_showcase_finds_its_loop` passes with the collecting of the kit's samples taken out of `write_showcase`: the paths into this computer's own library are found here. Fix: also check that the written Set's text holds no absolute path. (6) `src/selkeep.rs:385`: No test covers that a Shift block is let go when a clip never picked would be in it: with `fits` always true all tests pass. Fix: add a scene duplicated inside the block to `a_shift_block_stays_on_its_slots`.
