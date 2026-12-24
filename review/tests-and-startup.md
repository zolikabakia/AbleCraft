# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(39).md`](../ISSUES(39).md).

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

### - [x] 1035. Two more tests fail now and then under load: they wait for another thread with fixed time limits (as #994's did) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 07:55 UTC, commit `89724def` (Seen by the builder in fix run 13b; recorded by the reviewer)
- **Fixed:** 2026-12-24 10:03 UTC. Both tests now wait on the event, not a fixed time. convo: the builder's result is waited for itself (the done slot, a bounded 120 s poll that fails clearly) playing nothing meanwhile - the blocks played while waiting let the tail die away when the build was slow (that was the line that failed). single: a test-only record of each hand-over reader's first line and start time (READ_BEGAN); the test waits until its reader has begun (bounded 60 s poll) and closes after that reader's own HANDOVER_WAIT - on a loaded machine the reader began late and a close inside its wait read as an older launch's hand-over. Closing when the reader gives up was tried first and doesn't work on Windows (the listener cancels a stalled read only at the next connection and keeps a second handle)
- **To verify:** convo::tests::a_control_moved_while_playing_builds_off_the_audio_thread and single::tests::a_hand_over_cut_off_partway_opens_nothing pass; 200 rounds of both beside the full suite running again and again (17 rounds): no failure (done 2026-12-24); full suite 1149

`src/convo.rs (a_control_moved_while_playing_builds_off_the_audio_thread), src/single.rs (a_hand_over_cut_off_partway_opens_nothing)`: Seen by the builder in fix run 13b (2026-12-24): under heavy machine load `convo::tests::a_control_moved_while_playing_builds_off_the_audio_thread` and `single::tests::a_hand_over_cut_off_partway_opens_nothing` each failed once and pass alone and on a rerun. Both wait for another thread with a fixed time limit, so they depend on machine speed; a test that fails at random gets re-run until green and stops guarding anything.

**Fix:** Wait on the event itself (a channel, condvar or bounded poll with a generous limit that fails clearly) instead of a fixed sleep, as #994 did for the theme-cache and restart tests; run each 200 times beside the full suite to show neither fails.

### - [x] 1037. A plug-in bundle whose load starts between scan_guard::quitting and the forced exit stays on the skip list for good (#739 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 09:34 UTC. scan_guard keeps the folders whose copy is quitting (QUIT, one mutex): quitting() adds the folder before taking the fresh notes away, and note(.., Some(p)) writes nothing for a quitting folder - the check and the write both under the lock, so a note can't land between quitting and the forced exit. Per folder, so tests in one process don't stop each other
- **To verify:** plugins::tests::a_load_begun_after_quitting_isnt_noted (quitting, then a note for Late.vst3, the owner gone: take_hung leaves it out of nothing); with the check taken out it fails, Late.vst3 on the skip list - tried 2026-12-24; the other scan-guard tests and the full suite pass (1148)

`src/plugins.rs:820`: `finish_at` calls `scan_guard::quitting(dir)` (removing this copy's fresh note), then `shutdown_hosting()` (VST3 factory release and ExitDll, which can take a while), then terminates. The scan thread keeps running and can write a new note (`vst3_watch(Some(next_bundle))`) after `quitting` removed the old one; on the next start `take_hung` finds it with its owner gone and puts a bundle that never hung on plugin-skip.json until Rescan. #739's test writes its notes before `finish_at`, so it misses this.

**Fix:** A quit flag in scan_guard (with a mutex around `note`'s write and `quitting`'s removal); once set, `note(.., Some(p))` writes nothing. Test: `quitting(&dir)`, then `note(&dir, "vst3", Some("C:/Plugins/Late.vst3"))`, markers renamed to the GONE pid as the #739 test does: `take_hung` doesn't contain Late.vst3 (fails today).
