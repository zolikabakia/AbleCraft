# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(206).md`](../ISSUES(206).md).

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

### - [x] 1579. No test covers Capture MIDI and the keys still held at Stop going by the place that is heard (src/app.rs:2687, 4676): with either put back to the transport's own place all recording and capture tests pass (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 13:24 UTC, commit `8729c07d` (Cycle 18 follow-up validation)
- **Fixed:** 2026-12-31 23:38 UTC. Test added; the code was right
- **To verify:** `app::recording_tests::captured_and_held_notes_lie_where_they_were_played` (Capture MIDI, and keys still held at Stop; fails with either put back to the transport's own place)

`src/recording_tests.rs:570`: The code is right. Example: A later change puts one of them back and captured notes lie 100 ms late, unnoticed by the tests.

**Fix:** Add both, with a track at -100 ms, to `takes_land_where_they_were_played`.

### - [x] 1591. `--export` still refuses a Set because of samples or plug-ins on a muted track, or on a muted rack chain, that the file would never contain (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:27 UTC. `missing::in_mix` leaves out what is on muted tracks and returns (unless another track has them as sidechain or input), on tracks in a muted group without sends, on muted rack chains, kit returns and drum pads, and clips outside the part exported (`--loop`). The check after a render, `engine::not_running`, asks the same, so a muted track's plug-in isn't missed afterwards either.
- **To verify:** `cli_tests::an_export_misses_nothing_that_is_muted`

`src/missing.rs:89`: `in_mix` drops switched-off clips and devices but never looks at `mute`, although the engine's `mix_out` gives a muted track no output and no sends. Clips outside the loop also count with `--loop`. Example: A Set has an old idea track muted with its Track Activator, and that track's loop.wav is no longer on disk. `ablecraft --export out.wav Song.ablecraft` ends with 'export failed: the Set uses what isn't here ... sample not found: loop.wav', though the export would be identical without it. This is the same refusal #1567 removed for switched-off clips and devices.

**Fix:** Leave out muted tracks and chains, unless another track's sidechain or input takes its sound from them, and pass the export range so clips outside it are skipped.

### - [x] 1652. Several sound tests pass when a device puts out NaN, because `f32::max` drops NaN and the largest value or difference stays 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. One helper, `dsp_common::test_util::largest`, which is infinite for anything that isn't a number, in all the places named and in the other tests that ask for silence, no jump or no difference (looked through every maximum over sound in `src/`: craftfx, drumsamp, engine, fft, fx, fx2, fx4, fx5, grain, inst, multisamp, oversample, stems). Checks that ask for a sound loud enough fail on NaN already and stay.
- **To verify:** `dsp_common::test_util::what_isnt_a_number_is_the_largest`; with NaN put into what `through` and `lost` hear, `effect_tests::a_filter_thrown_over_octaves_never_bursts` and `no_effect_rests_before_its_sound_is_out` fail, and with NaN in the cut clip `playback_tests::a_clip_cut_after_a_tempo_change_plays_on` does

`src/effect_tests.rs:719`: In `a_filter_thrown_over_octaves_never_bursts` the `!most.is_finite()` check can therefore never see a NaN. The same happens in `the_filter_types_sound_as_they_did` (line 778), `a_changed_response_makes_no_click` (276, and its `same` maximum), `lost` (356, where NaN counts as silence) and src/playback_tests.rs:1033. Example: A change makes the Auto Filter's Clean circuit give NaN after a jump in cutoff. `m.max(NaN)` keeps `m`, so `most` stays small and finite, and `worst` stays 0 in the other test. Both tests pass although the device puts out no usable sound.

**Fix:** Compare through `worst_difference` or `codec_tests::worst`, which return infinity for a non-finite sample, or assert that every sample is finite before taking the maximum.

### - [x] 1653. A `--stress`, `--profile` or `--bench` run can lose its whole report after many minutes of measuring (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. `give_report` writes the file first and shows the report after, whatever becomes of the output; everything else `main` prints goes through `say`, which a closed pipe doesn't end either (`--help`, `--version`, `--export`, `--docs`, the demos).
- **To verify:** `report_tests::a_closed_pipe_loses_no_report`; tried with `--profile r.md | head -2`

`src/main.rs:577`: Each arm (lines 577, 586, 595) calls `println!("{report}")` before `write_report`, and `println!` panics when standard output is a closed pipe. Example: `ablecraft --bench r.md | head -5`: `head` exits after five lines, `println!` panics on the broken pipe, and `r.md` is never written.

**Fix:** Write the file first, then print with `write_all` and ignore the error, as `--licences` does.

### - [x] 1654. `ablecraft --screenshot` ends with exit code 0 when no picture was written (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The program ends with 1 and a message when no picture was written. The picture is made whole before the file is touched, so a kind it can't write leaves a file of that name as it was.
- **To verify:** `app::panel_tests::a_picture_that_isnt_written_is_said`, and a `.jpg` in `tools/linux-feature-check.sh`; tried on Windows: `--screenshot x.jpg` ends with 1, `x.png` with 0

`src/main.rs:711`: `screenshot_tick` (src/app.rs:8819) only logs a failed save, and it also closes the window after 3,000 frames without a picture; `main` then sets the exit code from the window's result alone. Example: `ablecraft --screenshot shot.jpg`: the image library is built with PNG support only, so the save fails. The program logs a warning, closes and returns 0, and a script goes on as if the picture were there.

**Fix:** Keep whether the picture was saved and exit with 1 and a message when it wasn't, as `--export` and the report modes do.

### - [x] 1655. Every run of the test suite leaves three Freeze recordings of about 2 MB each on the disk for good (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Both renders go through a guard (`Gone`) when the round ends or fails.
- **To verify:** `app::frozen_tests::a_set_that_cant_be_read_keeps_the_renders`, and the number of files in `%TEMP%/ablecraft-tests-home/Frozen` before and after a run of all tests: the same

`src/frozen_tests.rs:327`: `a_set_that_cant_be_read_keeps_the_renders` freezes in a Set with no path, so the renders go to the shared `%TEMP%/ablecraft-tests-home/Frozen` instead of the test's `TestDir`, and it ends while they are still there. Example: Run the tests repeatedly: the round with the stick pulled out leaves both renders and the other round leaves one. On this computer the folder already holds 57 "2 Audio Freeze 8" files, 126 MB.

**Fix:** Delete `render` and `spare` at the end of each round, through a guard that also runs when the test fails.

### - [x] 1656. The random-edit fuzz tests a track deletion that the app never makes (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Tracks go through `moving_tracks`, as in `App::delete_track`.
- **To verify:** `stress::tests::the_fuzz_deletes_as_the_app_does_and_counts_what_it_did`

`src/stress.rs:190`: Arm 1 of `edit` (lines 187 and 190) calls `s.tracks.remove`, while `App::delete_track` removes tracks inside `song.moving_tracks(...)`, which keeps references to tracks right. Example: A regression in `moving_tracks` breaks what points at the remaining tracks after a deletion. The fuzz never calls it when deleting, so `--stress` and `random_edits_keep_the_set_whole` still report no problem.

**Fix:** Remove them through `s.moving_tracks(|s| s.tracks.remove(..))`, as the fuzz already uses the app's own routines for devices.

### - [x] 1658. Setting both golden variables records every device again, not only the ones named (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. With both variables set only the devices named are recorded again, and the demo Set's recording stays.
- **To verify:** `golden::only_one_rewrites_the_golden_data` (its last part)

`src/golden.rs:281`: `every_device_sounds_as_recorded` checks `ABLECRAFT_WRITE_GOLDEN` first and returns after writing the whole file, so `ABLECRAFT_WRITE_GOLDEN_ONLY` (line 293) is never read; the demo Set's recording is rewritten too. Example: `ABLECRAFT_WRITE_GOLDEN=1 ABLECRAFT_WRITE_GOLDEN_ONLY=phaser cargo test golden`, meant for the Phaser alone, while another device's sound has changed by mistake. That device's wrong sound is recorded as right, and the tests pass from then on.

**Fix:** Look at `ABLECRAFT_WRITE_GOLDEN_ONLY` first, or refuse the two together.

### - [x] 1660. The fuzz's `check` accepts a Set in which a track has the same id as Main (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Main's id is among those looked at; it is its own (1, from `Song::empty`) and new ids count up from there.
- **To verify:** `stress::tests::the_check_catches_damage_the_fuzz_used_to_miss`

`src/stress.rs:116`: Its loop for duplicate ids covers the tracks and returns but not `s.master`, although the later loops for device ids and faders do include Main. Example: An edit gives a new track the id Main has. Anything looked up by track id can then reach the wrong one, but `check` returns Ok and the stress report says the Set is consistent.

**Fix:** Put `s.master.uid` into `uids` as well, after checking that Main's id is meant to be unique.

### - [x] 1661. The stress report's table of edits counts edits that did nothing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. `tally` counts an edit only when the Set is another one after it, in both fuzzes (`edit_fuzz` and `torture`).
- **To verify:** `stress::tests::the_fuzz_deletes_as_the_app_does_and_counts_what_it_did`

`src/stress.rs:239`: `edit` returns names such as "turn a device's control" and "remove a device" even when the chosen track has no devices, and the caller counts the name. Example: The dice pick arm 5 or 6 on a track without devices: the Set is unchanged, yet the report's count for that edit goes up. `random_edits_keep_the_set_whole` (`f.kinds.len() >= 12`) can also count a kind that never took effect.

**Fix:** Return a separate name (or None) when nothing changed and leave it out of the counts.

### - [x] 1662. On Windows, error messages from `ablecraft.exe` may vanish when only standard output is redirected (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Tried first, and it was so: with `>` the error was nowhere. It was also worse than described: with `2> FILE` the file stayed empty. It attaches to the console when either the output or the errors have nowhere to go, and gives back the handles that did.
- **To verify:** `python tools/check-windows-exe.py ablecraft.exe` (the Windows build runs it): a wrong option with `> FILE` shows in the console, with `2> FILE` in the file; the build before fails both

`src/main.rs:445`: `attach_parent_console` looks at the output handle alone and skips `AttachConsole` when that one exists, so standard error may have nowhere to go. Example: From cmd, `ablecraft.exe --bench "no folder\r.md" > log.txt`: the report goes to log.txt, but the message that the file couldn't be written may appear neither in the console nor in the log. This was read from the code, not tried.

**Fix:** Check by running a failing command with only `>` redirected; if the message is lost, also attach when `STD_ERROR_HANDLE` is missing, keeping the redirected output handle.

### - [x] 1709. The filter-burst test passes a filter that gives infinity or NaN even at rest (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. A filter that gives infinity or NaN at rest fails.
- **To verify:** `fx_sweep::no_filter_bursts_when_it_is_thrown`: with an infinity put into every run it fails

`src/fx_sweep.rs:301`: The resting level `still` is then infinity, so `most > still * 4.0 + 1.0` is never true. Example: A change makes a filter blow up at a setting without being moved: `still` is infinity, no run is reported and the test stays green.

**Fix:** Also fail when `still` or `most` is not finite.

### - [ ] 1733. Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/scriptview.rs:1228`: Example: Script tests pinned to one core with 4 test threads and nothing else on it: failed in 1 of 9 runs, with running: true in the answer.

**Fix:** In the tests, run finish(&mut app) and read script_output before checking the result.

### - [ ] 1734. The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/scriptview.rs:977`: Example: One core shared with 3 to 10 busy loops: slices of 318, 407 and 433 ms failed the first (1 of 6 runs, then every run); 234 ms failed the second in 3 of 3 runs.

**Fix:** Measure the thread's processor time, or take the fastest of several slices.

### - [ ] 1735. Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/scriptview.rs:1243`: Example: One core shared with 10 busy loops and 16 test threads: 'The script ran out of time (it may run 10 s)'.

**Fix:** Give these tests a longer limit or a shorter loop.
