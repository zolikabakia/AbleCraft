# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(77).md`](../ISSUES(77).md).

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

### - [x] 1828. The same tests overlook up to 12 wrong blocks anywhere in the sound, as long as none of them are neighbours (Low)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-02 (separate reviewer), partial:** The two tests named are fixed: `one_wrong_block_is_told` fails with any lone block overlooked, and one silent sample put into every export of `an_export_moves_its_mixer_with_the_sound` is told (before: none). But the new rule made the third user of `differs`, `synced_effects_follow_the_sound_they_get` (src/wait_tests.rs:520), blind for mod_lfo: `jumps` (line 135) takes any change over 0.004 from one block to the next for a jump, which the LFO's sweep makes in 4,100 to 4,700 of 6,850 blocks, and the old limit of 12 lone blocks is gone. Tried: of 1,000 single wrong blocks only 270 to 350 are told, and 319 to 361 silent blocks, every other one, give an empty list where the old `differs` told all of them. Fix: in `jumps` count a block only where its step is far larger than the steps beside it (or give that test the places where the loop comes round), and put a limit on how many lone blocks are overlooked.
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. One block alone is overlooked only where the sound jumps anyway: where the sound without the wait jumps, and in an export at the lane's step alone (and where the clip's envelopes begin again)
- **Fixed again:** 2027-01-02 13:55 UTC. Test only. `jumps` counts a block only where its step is over 8 times the steps two blocks before and after, so a slope or a sweep is none: in the lanes' real sounds it finds 5 to 16 jumps, where the slopes alone gave hundreds, and the test asks for no more than 16. `differs` overlooks at most 12 lone blocks at jumps; with more it overlooks none (7 is the most any sound here has). `synced_effects_follow_the_sound_they_get` overlooks none at all: no block of its sounds differs. Its three users were all looked at (the third, the export, names its jumps itself); the `differs` in src/fx_sweep.rs is another function, which overlooks nothing
- **To verify:** `engine::wait_tests::one_wrong_block_is_told`, which fails with any lone block overlooked; `the_mixer_moves_with_the_sound_it_holds`, `an_export_moves_its_mixer_with_the_sound` and `synced_effects_follow_the_sound_they_get` pass with it; for the last fix: `engine::wait_tests::one_wrong_block_is_told`, now also with a sweeping and a sloping sound (each single wrong block told but at the one jump, every other block silent told) and with 12 and 13 lone blocks at jumps, and `the_mixer_moves_with_the_sound_it_holds`: both fail with the old `jumps`, the first also without the limit

`src/wait_tests.rs:128`: `differs` drops every lone block when there are 12 or fewer, though its comment allows this only where a lane jumps (a loop's end, a moved playhead). The export test uses it too, and an export has no loop wrap or moved playhead. Example: With something early in the Set, an export gets one silent or clicking 64-frame block at its start or where its tail begins. That is one lone block, so `differs` returns an empty list and `an_export_moves_its_mixer_with_the_sound`, which is meant to cover the export's end and tail, passes.

**Fix:** Pass in the blocks where a jump is expected and forgive only those; for the export, only the one at the lane's step.

### - [x] 1902. No test holds `rets.clear()` in `sync_with` (#1747): all 1,871 tests pass without it, though then a track turned off by another one's Solo would still feed its returns (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Test only
- **To verify:** `engine::solo_tests::a_track_quiet_by_solo_feeds_no_return`, which fails without `rets.clear()`

`src/engine.rs:3763`: Example: The line is lost in a later change: soloing the drums lets the vocal's reverb through, and no test says so.

**Fix:** In `solo_tests`, solo one track, send another to a return that isn't soloed, and expect silence from it.

### - [x] 1903. Two parts of #1736 no test guards: the restart asked for by the host itself when a loaded state changes the latency and the plug-in doesn't ask (the tests pass without it, as the tests' plug-in always asks), and the VST3 host's own restart (held keys struck again, settings not sent over the patch), of which only the flags are tested (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:11 UTC. Tests only: the CLAP tests' plug-in has a quiet kind that asks for nothing, and the VST3 host has a small plug-in of its own for the tests (`vendor/soundcraft-vst3-host/src/ffi/fake.rs`)
- **To verify:** `plugin::tests::a_quiet_plugins_new_latency_is_read_too` (CLAP) and `plugin::tests::a_restart_leaves_the_patch_and_strikes_the_held_keys` (VST3)

`vendor/soundcraft-clap-host/src/plugin.rs:534`: Example: Either is broken later and the tests stay green.

**Fix:** A stand-in that changes its latency with a state and stays quiet, and a small VST3 stand-in like ffi/fake.rs.

### - [x] 1909. the_chorus_sweep_moves_smoothly can't see a jump when Rate is turned: it turns Rate by 0.03 Hz at 600 s, which is exactly 18 cycles, so the old picture passes that step and fails only at the one where the sound stops (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Test only: the clock runs to 607 s
- **To verify:** `app::panel_tests::the_chorus_sweep_moves_smoothly`, which fails with the sweep taken from the time alone

`src/panel_tests.rs:1279`: Example: The jump of #1848 could come back unnoticed if the picture still held its place at silence.

**Fix:** Run the clock to another time, such as 607 s, and check that the old formula fails there.

### - [x] 1910. No test reaches where the start notes the folder that couldn't be opened (autosaves_lost): with that line giving None every test passes (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Test only: a real start in a home of its own, in a second run of the test program
- **To verify:** `app::panel_tests::a_start_notes_the_autosaves_folder_it_lost`, which fails with the line giving None

`src/app.rs:1218`: It works (tried through the start). Example: The line could be lost and Settings would call the old folder new again (#1852).

**Fix:** A test that starts with a chosen folder that can't be opened.

### - [x] 1911. On Windows and Linux no test notices when hint() stops turning the keys into the computer's own, although the control bar's test lets its help texts off for that reason (#1854) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Test only: a test can have the key texts written as on a Mac (`commands::as_on_a_mac`)
- **To verify:** `app::panel_tests::on_a_mac_the_texts_name_its_keys`, which reads the Info View's text of a lane and fails when `hint` leaves the keys as they are

`src/app.rs:8901`: Example: The Info View could show Ctrl on a Mac again unnoticed.

**Fix:** Let a test choose the platform.

### - [x] 1912. controls_are_called_what_they_show never draws five of the controls renamed with #1746, so their old names pass: Back to Arrangement (not in its list either), Show/Hide Take Lanes, Clip Record, Chain Mixer Fold Button and Group Slot Launch Button (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Test only: all five are drawn, and Back to Arrangement is in the list
- **To verify:** `app::panel_tests::controls_are_called_what_they_show`, which fails with any of the five old names

`src/panel_tests.rs:509`: Example: One of them could get its old shared name back unnoticed.

**Fix:** Arm a track, show its take lanes, give it a rack and the group's track a clip.

### - [x] 1915. No test notices when the Granular Delay's room for Spray beside a turned grain is taken out: `long_turned_grains_stay_on_the_beat` has Spray at 0 throughout (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Test only: a case with Spray at 500 ms, Pitch -36 and a time that fits only without it, and the same one without Spray
- **To verify:** `fx3::tests::long_turned_grains_stay_on_the_beat`, which fails with Spray's part taken out

`src/fx3.rs:399`: The code is right. Example: The Spray part is lost in a later change: long synced repeats with low pitch and Spray come up to 0.5 s early, and nothing fails.

**Fix:** Add a case with Spray at 500 ms, Pitch -36 and a time that fits only without it.

### - [x] 1919. `a_loop_that_cant_pause_gives_the_window_back` can still fail on a busy computer: it gives the script one slice of 10 ms and wants the loop that can't pause to be reached in it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 12:03 UTC, commit `663eea4ba` (Validation of the fixes of 2027-01-02)
- **Fixed:** 2027-01-02 13:55 UTC. Test only. The script is resumed while the answer is Paused, each slice timed by itself, and the first slice has no time, so every run has the busy computer's case (for the sort and the gsub). Looked at the other script tests: they resume until the end already
- **To verify:** `script::tests::a_loop_that_cant_pause_gives_the_window_back`, which fails with one slice only

`src/script.rs:973`: Example: On one core shared with 12 busy loops it failed once in some 95 runs, at the check for "can't pause" (with the slice cut to nothing it always does: Paused).

**Fix:** Resume again while the answer is Paused, as the other tests do, or give a longer slice.
