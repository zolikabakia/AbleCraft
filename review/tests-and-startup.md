# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(114).md`](../ISSUES(114).md).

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

### - [x] 1733. Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)
- **Fixed:** 2027-01-02 10:11 UTC. Already handled in `8a94b609c`: in this test and its neighbour a slice lasts until the script ends or asks for something (`WHOLE`), however slow the computer is. Looked at again: no other Script window test expects an end within one slice
- **To verify:** `scriptview::tests::each_allow_runs_only_the_script_it_showed`, on a busy computer

`src/scriptview.rs:1228`: Example: Script tests pinned to one core with 4 test threads and nothing else on it: failed in 1 of 9 runs, with running: true in the answer.

**Fix:** In the tests, run finish(&mut app) and read script_output before checking the result.

### - [x] 1734. The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)
- **Fixed:** 2027-01-02 10:11 UTC. Already handled in `8a94b609c`: the two tests no longer go by 200 and 250 ms; they ask that a slice gives the window back at all, and that Stop, or the run's own limit, ends it
- **To verify:** `scriptview::tests::an_endless_loop_keeps_the_window_usable_and_stop_ends_it` and its neighbour in src/script.rs, on a busy computer

`src/scriptview.rs:977`: Example: One core shared with 3 to 10 busy loops: slices of 318, 407 and 433 ms failed the first (1 of 6 runs, then every run); 234 ms failed the second in 3 of 3 runs.

**Fix:** Measure the thread's processor time, or take the fastest of several slices.

### - [x] 1735. Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)
- **Fixed:** 2027-01-02 10:11 UTC. In the tests a script may run ten minutes, not ten seconds (`Limits::default`); the tests of the limit itself give their own. The program's limit is as it was
- **To verify:** the Script window's tests, on a busy computer

`src/scriptview.rs:1243`: Example: One core shared with 10 busy loops and 16 test threads: 'The script ran out of time (it may run 10 s)'.

**Fix:** Give these tests a longer limit or a shorter loop.

### - [x] 1741. `a_take_begun_while_playing_keeps_what_was_played` passes with `p.count_in.is_some()` taken out of `played_on` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. The test presses Record just after a count-in's end too: the take begins where the count-in ended, with no wait, with a track at -100 ms and with a device that has latency
- **To verify:** `app::recording_tests::a_take_begun_while_playing_keeps_what_was_played`, which fails with `p.count_in.is_some()` taken out

`src/recording_tests.rs:1`: Example: The check is lost in a later change: a take begun 80 ms after a count-in starts at beat 3.88 instead of 4 and holds what was played in the count-in. No test says so.

**Fix:** Add Record pressed just after a count-in's end with a track at -100 ms.

### - [x] 1742. `a_looped_note_sounds_on_behind_effects_that_move_it` passes with `again_after_its_off` taken out of MIDI Echo (src/engine.rs:2362) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. A test of MIDI Echo with its time turned down while an echo waits for its end: that is where the line counts (with the time left alone, the old echo's end never comes after the new one's start, so a note as long as its loop shows nothing)
- **To verify:** `engine::held_tests::an_echo_turned_shorter_leaves_the_next_pass_whole`, which fails with `again_after_its_off` taken out of MIDI Echo

`src/held_tests.rs:1`: Example: The line is lost in a later change and an echo's late note-off ends the echo of the next pass; no test says so.

**Fix:** Add MIDI Echo with a note as long as its loop.

### - [x] 1743. `a_clock_in_bunches_is_followed` passes with the longer count for bunched clocks (`if bunched { 49 } else { 25 }`) taken out (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. The test wants the tempo within 3 % from the first one given on (with the short count it was 7 % off at first)
- **To verify:** `app::outside_tests::a_clock_in_bunches_is_followed`, which fails with the longer count taken out

`src/midi_in.rs:1`: Example: The longer count is lost in a later change and the tempo followed from a bunched clock wavers more at the start; no test says so.

**Fix:** Check how steady the tempo is from the second beat on, or drop the longer count.

### - [x] 1744. `a_move_is_written_where_it_is_heard` passes with `write_rides` back at the transport's own place, and no test covers the locator (`App::locator_beat`, src/app.rs): only `ride_frame` is held (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. A test with a control moved and let go within one frame, and a locator set, with and without the 100 ms wait
- **To verify:** `ride::tests::a_click_and_a_locator_lie_where_they_are_heard`, which fails with either of the two at the transport's own place

`src/ride.rs:141`: Example: Someone puts `self.rv.beat` back in `write_rides` or `locator_beat`: every test passes, and a control clicked once during playback, or a locator, lies the wait late again.

**Fix:** Add to it one move made and let go within a frame, and a locator set there, with the 100 ms wait.

### - [x] 1745. `a_plug_in_is_found_without_a_scan` calls `reach`, not `create`: it passes with `reach_here(id)?` taken out of `create`, and no test loads one real bundle through `know` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. The hosts are asked for a plug-in, or for its table, only by two functions that want the word of `reach` for it (`Reached`, which nothing else can make): with the call lost, AbleCraft doesn't compile. Loading one real bundle alone still needs a real plug-in (docs/TRY-OUTS.md has loading one)
- **To verify:** `plugins::tests::a_plug_in_is_found_without_a_scan`, which also sees that the hosts are named in those two functions alone

`src/plugins.rs:983`: Example: The call is lost from `create` in a later change: all tests pass and the first plug-in used loads every installed one again, with the window frozen.

**Fix:** A test through `create` with a stand-in host, or a tiny CLAP plug-in built for the tests.

### - [x] 1748. Each run of the tests leaves empty files in the temp folder for good: 19 single-*.lock on Windows, 16 and some 15 ablecraft-test-*.sock on Linux (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. The lock and the socket of each of these tests are in a folder of its own, which goes with them
- **To verify:** `single::tests::the_tests_leave_nothing_in_the_temp_folder`, which fails with the lock back in the temp folder; and a run of all of src/single.rs' tests left nothing new in the temp folder on Windows

`src/single.rs:408`: Example: After many runs the temp folder holds hundreds of empty files. Nothing breaks.

**Fix:** Let those tests use a TestDir for the lock and the socket.

### - [x] 1749. The Sample End test still takes NaN for silence (f32::max over the device's own output), as do some silence checks on the engine's output, though #1652's Fixed line says all such tests were changed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-02 10:11 UTC. The level checks on the engine's output, the Sample End test's with them, use one helper (`test_util::louder`) that fails on what isn't a number: 44 places in src/engine.rs and the test files
- **To verify:** `dsp_common::test_util::a_level_wants_numbers`, and those tests

`src/engine.rs:12120`: Example: A sampler giving NaN after its sample end passes the test that it stops.

**Fix:** Use test_util::largest there too.

### - [x] 1824. An error message sent to a closed pipe still ends the program with a panic and exit code 101 instead of its own code (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. Errors are written by `complain`, which ignores a closed output as `say` does: in src/main.rs, in the picture's error in src/app.rs, and in ablecraft-cli. Every other `eprintln!` in src/ is in a test
- **To verify:** `report_tests::a_closed_pipe_loses_no_report`, which finds no `println!` or `eprintln!` in the program's own text of those three files. Tried on Windows with an error output nobody reads: `--bogus` ends with 2 and a failed `--export` with 1, where the release before ended with 101 each time

`src/main.rs:489`: #1653 replaced `println!` with `say`, but `eprintln!` panics in the same way when stderr is closed; it is used for the usage text here, in `give_report` (line 313), in `fail` (line 500) and in the other messages of `main`. The test `a_closed_pipe_loses_no_report` leaves `eprintln!` out of its count on purpose. Example: `ablecraft --bogus 2>&1 | head -1`: `head` takes the first line and exits, the second `eprintln!` (USAGE) can then hit the closed pipe and panic, and the exit code is 101, not 2. In `give_report`, a report that couldn't be written, with stderr closed, ends in a panic before `plugins::finish(1)` runs.

**Fix:** Write errors with a `say`-like helper that ignores a failed write to stderr, and count `eprintln!` in the test too.

### - [x] 1826. The stress report still counts devices that were refused as edits made (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. The number the next device gets is left out of the comparison
- **To verify:** `stress::tests::the_fuzz_deletes_as_the_app_does_and_counts_what_it_did`, now with an instrument an audio track refuses; it fails with the number compared

`src/stress.rs:172`: `tally` compares whole Sets, and `Song::device` raises `next_uid` before `put_device` decides, so a refused device leaves the Set 'changed' by its id counter alone. It happens in `edit`'s "add a device" whenever an instrument or a MIDI effect lands on an audio track. #1661 was meant to end such counts, and its test checks only three other edits. Example: The fuzz draws an instrument for an audio track. `put_device` returns an error and the chain stays as it was, but `next_uid` went up by one, so `was != now` holds and the report's "add a device" row goes up by one for an edit that did nothing.

**Fix:** Leave `next_uid` out of the comparison (set both to the same value first), and add a refused device to the test.

### - [x] 1827. The Delay Compensation tests pass when the delayed sound is NaN. `differs` keeps only blocks where `(a - b).abs() > by`, which is false for NaN. Both `the_mixer_moves_with_the_sound_it_holds` and `an_export_moves_its_mixer_with_the_sound` rest on it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. A block counts as different unless every difference in it is within the limit, so what isn't a number does
- **To verify:** `engine::wait_tests::one_wrong_block_is_told`, which fails with the old comparison

`src/wait_tests.rs:125`: Example: A later change makes the held-back path put out NaN whenever a track is at -100 ms. `later` is NaN from some block on, no block is listed as different, and both tests pass with broken sound.

**Fix:** Count a block as different unless every difference is `<= by`, or return every block when a value isn't finite, as `worst_difference` does.

### - [x] 1828. The same tests overlook up to 12 wrong blocks anywhere in the sound, as long as none of them are neighbours (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. One block alone is overlooked only where the sound jumps anyway: where the sound without the wait jumps, and in an export at the lane's step alone (and where the clip's envelopes begin again)
- **To verify:** `engine::wait_tests::one_wrong_block_is_told`, which fails with any lone block overlooked; `the_mixer_moves_with_the_sound_it_holds`, `an_export_moves_its_mixer_with_the_sound` and `synced_effects_follow_the_sound_they_get` pass with it

`src/wait_tests.rs:128`: `differs` drops every lone block when there are 12 or fewer, though its comment allows this only where a lane jumps (a loop's end, a moved playhead). The export test uses it too, and an export has no loop wrap or moved playhead. Example: With something early in the Set, an export gets one silent or clicking 64-frame block at its start or where its tail begins. That is one lone block, so `differs` returns an empty list and `an_export_moves_its_mixer_with_the_sound`, which is meant to cover the export's end and tail, passes.

**Fix:** Pass in the blocks where a jump is expected and forgive only those; for the export, only the one at the lane's step.

### - [x] 1829. `a_delay_turned_while_it_sounds_doesnt_crackle` passes when one channel's sound is broken (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. Each side must be all numbers before its bend is taken
- **To verify:** `effect_tests::a_delay_turned_while_it_sounds_doesnt_crackle`, which fails with the right side NaN

`src/effect_tests.rs:895`: `sharp` now divides `bend` by `largest`; for a channel with NaN both are infinite, so the result is NaN, and `f32::max` between the two channels drops it. #1652 was meant to close this gap. Example: Turning Delay on the Chorus makes its right channel NaN while the left stays clean. `sharp(left).max(NaN)` gives the left's value, `turned < still + 0.012` holds, and the test passes.

**Fix:** Assert that `largest(y)` is finite in `sharp`, as `peak` does in `a_moving_comb_does_not_crackle`, or combine the channels with `largest`.

### - [x] 1830. `a_reset_lets_the_pedal_up` says it covers every instrument, but never checks that one makes a sound (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. The test plays keys that sound on each instrument, gives the Drum Sampler Kit's pads a sample, wants a level before the reset and after it, and fails when an instrument can't be made. External Instrument is left out by name: it has no sound of its own
- **To verify:** `effect_tests::a_reset_lets_the_pedal_up`, which fails with the kit's reset taken out

`src/effect_tests.rs:1280`: It compares near-silence with near-silence, so an instrument that plays nothing on the keys used (60, 64, 72) passes unchecked. `golden.rs` says the Drum Kit and Drum Synth play nothing on C3, and the kit's sample goes to its target pad alone. An instrument that can't be created returns an empty list, which passes as well. Example: The Drum Kit's `reset` stops clearing its waiting hits. In the test the kit has no sample on pads 60, 64 or 72, so `fresh`, `pedalled` and `waiting` are all silent and the test passes.

**Fix:** Play keys that sound (as `bench::profile_notes` and `give_sample` do), assert a level before the reset, and fail when `create` returns None.

### - [x] 1831. `two_notes_on_one_frame_both_end` passes when one of the two notes is never played (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. Not both are meant to sound: the later of the two is played in the other's place, for its own length (`end_held`), and the instrument is told one. The test now wants exactly that
- **To verify:** `engine::held_tests::two_notes_on_one_frame_both_end`, which fails with the later note left out

`src/held_tests.rs:154`: It checks that every note seen ends and that at least one began, but not that there are two. Example: A later fix for hanging notes drops the second note-on of the same pitch and frame. The instrument hears one note that ends properly, and the test still passes although a note is lost.

**Fix:** Also assert how many notes of pitch 48 were told to the instrument in each case (two, if both are meant to sound).

### - [x] 1832. `a_new_autosaves_folder_waits_for_the_next_start` doesn't test its 'nothing changed' half (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. The unchanged case has a store in the folder autosaves go to, and wants no such line at all
- **To verify:** `app::panel_tests::a_new_autosaves_folder_waits_for_the_next_start`, which fails with the line always shown

`src/panel_tests.rs:327`: In that case `.filter(|_| changed)` sets `app.recovery` to None, so the line can't appear whatever the code does, and the folder named for that case (`autosave_dir()`) is never used. Example: The comparison `s.dir() != autosave_dir()` in src/dialogs.rs:719 is lost or turned into always true. Settings then always says a new Autosaves folder waits for the next start, and the test still passes.

**Fix:** For the unchanged case give the app a store opened on the folder `prefs::autosave_dir()` returns, with that location set to a test folder.

### - [x] 1833. `the_linux_check_sees_a_refused_call` may fail now and then on Linux with 'Text file busy' (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 10:11 UTC. A program a test writes and runs is written by a process of its own (`test_dir::write_program`), so no other test's process can hold it open: here and in the six other places that do so, in src/main.rs and src/desktop.rs
- **To verify:** on Linux, `packaging_tests::the_linux_check_sees_a_refused_call` and the tests of install.sh

`src/main.rs:1606`: It writes the stand-in program and runs it right away, while other tests start processes in parallel; one forked during the write holds the file open for writing until its own exec. This is a rare race that I did not see happen. Example: On a busy CI machine another test starts git or python while `std::fs::write(&program, ..)` has the file open. The check script's `"$B" --mcp` then fails with ETXTBSY, and the case that should pass reports failures.

**Fix:** Have the script started through `sh` instead of executed directly, or try again when the run ends with 'Text file busy'.

### - [x] 1882. `stop_ends_a_slot_take_and_the_song` doesn't cover the slot's record button asking the engine whether the song plays (`audio_record_into_slot`): it passes with the screen's copy put back there (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-02 10:11 UTC. A test that presses the slot's record button after the engine has stopped and before the screen has read it: the song starts at the insert marker
- **To verify:** `app::recording_tests::a_slot_take_begun_just_after_a_stop_starts_the_song`, which fails with the screen's copy put back

`src/recording_tests.rs:993`: The code is right (tried). Example: The button could go back to the screen's copy unnoticed: pressed just after Stop, it would record with the transport stopped.

**Fix:** Add starting a slot recording in the frame after a stop.

### - [x] 1883. The 200 ms case of `a_held_fader_stays_down_round_the_loop` passes when the carrying over is off only for a wait, so it doesn't guard the case #1816 is about (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-02 10:11 UTC. The test also runs with the loop from beat 4 to 8
- **To verify:** `ride::tests::a_held_fader_stays_down_round_the_loop`, which fails with the carrying over off for a wait alone

`src/ride.rs:483`: Example: The part for Delay Compensation could be broken unnoticed; with the loop at beats 4 to 8 the fault shows for about one screen frame.

**Fix:** Run it with a loop that does not begin at beat 0 too; there the fault shows.

### - [x] 1884. The test for reversed grains passes with the 100 % part of #1786 taken out: its loud stretch (88,000 to 96,000) also holds what the old code played (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-02 10:11 UTC. Backwards at 100 % only the last 3,000 samples are loud; the forward run keeps its own stretch
- **To verify:** `grain::tests::reversed_grains_stay_where_position_is`, which fails with the shift applied to reversed grains

`src/grain.rs:1424`: Example: The shift from the end is applied to reversed grains again by mistake: they start a grain too early and no test notices.

**Fix:** Make only the last 3,000 samples loud for Position 100 %, and let the forward run use its own stretch.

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
