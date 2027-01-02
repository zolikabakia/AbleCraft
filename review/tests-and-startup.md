# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(60).md`](../ISSUES(60).md).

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

### - [x] 1919. `a_loop_that_cant_pause_gives_the_window_back` can still fail on a busy computer: it gives the script one slice of 10 ms and wants the loop that can't pause to be reached in it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 12:03 UTC, commit `663eea4ba` (Validation of the fixes of 2027-01-02)
- **Fixed:** 2027-01-02 13:55 UTC. Test only. The script is resumed while the answer is Paused, each slice timed by itself, and the first slice has no time, so every run has the busy computer's case (for the sort and the gsub). Looked at the other script tests: they resume until the end already
- **To verify:** `script::tests::a_loop_that_cant_pause_gives_the_window_back`, which fails with one slice only

`src/script.rs:973`: Example: On one core shared with 12 busy loops it failed once in some 95 runs, at the check for "can't pause" (with the slice cut to nothing it always does: Paused).

**Fix:** Resume again while the answer is Paused, as the other tests do, or give a longer slice.

### - [x] 1920. By reading, and in the host's own test: a VST3 plug-in that refuses to start because of a control's value is tried again when the control is moved back, but without the new value, which waits for a block it never plays, so it refuses again (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 14:04 UTC, commit `a2ba36de2` (Validation of the fixes of 2027-01-02)
- **Fixed:** 2027-01-02 14:52 UTC. Before the new try the VST3 host hands the changed values to the plug-in's edit controller (`Vst3Plugin::prepare`), so a plug-in that keeps controller and processor in one starts with them. One in two parts gets values with a block alone, and VST3 allows none while it is off: the notice now says to take the plug-in out and put it in again when a control doesn't bring it back
- **To verify:** `plugin::tests::a_plugin_that_refused_is_tried_again_with_the_next_change` in vendor/soundcraft-vst3-host, for both kinds: it fails without the values handed over; `app::patch_tests::a_plug_in_that_refuses_to_start_is_named_and_comes_back` for the notice's words; with real plug-ins: docs/TRY-OUTS.md (1900)

`vendor/soundcraft-vst3-host/src/plugin.rs:383`: The Fixed line of #1900 says the VST3 host does the same as the CLAP one. Example: A VST3 plug-in refuses a mode it was automated to; the mode is moved back: still off, though the notice says a control brings it back.

**Fix:** Give it the value before the start where it takes one, or say in #1900 and the notice that such a plug-in comes back with another patch or when the Set is opened again.

### - [x] 1921. When one of the VST3 host's tests fails, the test program can print its results and then not end (seen with the new try after a control taken out and all tests run together; not with one thread) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 14:04 UTC, commit `a2ba36de2` (Validation of the fixes of 2027-01-02)
- **Fixed:** 2027-01-02 14:52 UTC. The cause was another test: `garbage_files_are_errors_not_crashes` asks for a plug-in that isn't there, and the search for it loaded every VST3 plug-in this computer has into the test program, where they crash or hang it as it ends (12 runs of 12 with a failed test: 8 hung, 4 crashed; the test alone crashed after its ok). It looks in its own folder now; the CLAP host's twin had the same and looks in its own too. AbleCraft's own tests keep to folders of their own already
- **To verify:** `garbage_files_are_errors_not_crashes` in both hosts asks that the search found none of the computer's own plug-ins (shows only where some are installed: it failed for both here without the fix); with a VST3 test failing on purpose the program ended at once, 12 times of 12

`vendor/soundcraft-vst3-host/src/ffi/fake.rs:223`: Not looked into why. Example: A failing VST3 test shows on GitHub as a step that hangs until its time limit, not as a failed test.

**Fix:** Find what holds the program's end, or give that CI step a time limit.
