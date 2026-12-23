# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(48).md`](../ISSUES(48).md).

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

### - [x] 993. The MCP end-to-end check tools/mcp-check.py fails on main: it still expects one assistant's playback to wake another assistant's wait (#826 changed that) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 21:50 UTC, commit `53102911` (Fix run 9, found by the builder and recorded by the reviewer)
- **Fixed:** 2026-12-23 23:48 UTC. tools/mcp-check.py's wait step follows #826: (A) a second assistant waits 4 s while the first starts playback - the wait must end with nothing changed; (B) it waits 20 s while the person starts playback through AbleCraft's control channel (app.command playback.play, as a click) - the wait must end saying so. ablecraft_home.started gives AbleCraft --control and its token. tools/mcp-check-test.py's stand-in answers the control channel and models #826, with two new broken modes
- **To verify:** python tools/mcp-check.py target/release/ablecraft.exe prints PASS on main (A: 4.0 s, nothing changed; B: 1.0 s, Playback started); with absorb_own taken out it prints FAIL (woken by another assistant's playback), with the playing change ignored FAIL (the person's playback not seen) (both tried 2026-12-24); python tools/mcp-check-test.py prints PASS (five modes)

`tools/mcp-check.py:94-131`: The check starts a second assistant whose `wait_for_change` waits while the first starts playback, and fails with 'wait_for_change (no answer or no change seen)'. Since #826 an assistant's own changes (and playback it starts) no longer wake other waits the way the check assumes, so the check fails on main with or without later changes (found by the builder in fix run 9, checked against the unchanged script). A check that always fails hides real failures.

**Fix:** Make the second assistant's wait see a change that should wake it after #826 (for example a change made through the app's own UI path or a Set edit, per the rule #826 set), or assert the new rule outright: playback started by another assistant does not end the wait early. Run the check on the release build; it must pass on main and fail when the wake is broken.

### - [x] 994. Two tests fail now and then under load: the shared theme-cache test and the MCP restart test (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 21:50 UTC, commit `53102911` (Fix run 9, found by the builder and recorded by the reviewer)
- **Fixed:** 2026-12-23 23:40 UTC. Theme cache: craft_theme builds through craft_theme_in(cache, key); the test uses a cache and a key of its own, so another test switching the theme and back between its two calls can't rebuild it (no retry loop). MCP: the restart test waits (up to 30 s) for its request to be queued - a test-only record of the ports whose server queued a request (QUEUED_ON) - instead of sleeping 400 ms; the port test tries the port again for up to 10 s, in case a test asking for any free port was given it
- **To verify:** craftui::theme_cache_tests::the_craft_theme_is_not_rebuilt_every_frame (fails with the cache never hit: 284 allocations), mcp_live::restart_tests::queued_requests_are_refused_when_the_server_restarts and mcp_live::tests::a_restarted_server_gets_its_port_back pass; 200 rounds of the theme tests and of mcp_live, each in one process, beside the full suite running again and again: no failure (done 2026-12-24)

`src/mcp_live.rs:1970 (a_restarted_server_gets_its_port_back); the theme-cache test in src/theme.rs`: Seen by the builder in fix run 9: under a loaded machine the theme-cache test (it shares a process-wide cache with other tests running in parallel) and the MCP restart test (timing: the port is taken back while the old listener lets go) fail now and then and pass when run again. A test that fails at random gets re-run until green and stops guarding anything.

**Fix:** Give the theme-cache test its own cache (or a lock the other users of the cache take), and have the restart test wait for the old listener to close (a bounded retry on the port) instead of a fixed time; run each 200 times in parallel with the suite to show neither fails.
