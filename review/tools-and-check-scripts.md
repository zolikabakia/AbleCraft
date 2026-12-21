# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(88).md`](../ISSUES(88).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 560. mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 13:10 UTC, on top of commit `289c039`. mcp-check.py's waiter thread is a daemon and the other process it starts is killed after the wait; a wait_for_change with no answer, an error or no change seen is counted as a failure.
- **Note:** 2026-12-11 13:45 UTC. Tried against the release build: the check no longer hangs and ends, but it printed 'wait_for_change answered after 20.0 s: Nothing changed while waiting.' and PASS - no change seen still passes (#590).
- **Note:** 2026-12-17 22:58 UTC. Checked: every part of the Fix is in `tools/mcp-check.py` (daemon thread, line 115; the second process killed, 123-127; no answer, an error or no change counted as a failure, 133). Nothing is left unfixed; the one case never run is a wait that gets no answer at all.
- **Fixed (the rest):** 2026-12-21 01:19 UTC, nothing more to change: its rest, #590 (no change seen counted as a failure), is fixed and verified (FIXED.md); every part of its own fix is in tools/mcp-check.py (as the 2026-12-17 note says)
- **To verify (the rest):** a run of tools/mcp-check.py against the release build (as #590 was verified): it ends, and a wait_for_change that sees no change, errs or gives no answer is a failure; with the waiter thread not a daemon, or the missing answer not added to the failures, a wait that gets no answer hangs or passes

`tools/mcp-check.py:107`: the waiter thread's readline (line 100) blocks with no time limit and the thread isn't a daemon, and after `th.join(30)` a missing answer is only printed (lines 108-109), never added to `failures`. A bug that stops `wait_for_change` from noticing the tempo change prints `wait_for_change answered after 0.0 s: None` and then PASS, and the interpreter never exits because the thread is still in readline, so CI or the person running it waits forever.

**Fix:** Make the thread a daemon (or kill `other` after the join), add `wait_for_change` to `failures` when it gave no answer, an error or no `what`, and end the `other` process.
- **Checked:** 2026-12-21 03:20 UTC, a separate validation at `62029a3b` (release build): tools/mcp-check.py prints PASS (the wait answered in 1.1 s), and FAIL when the change is never made (the wait answers "Nothing changed" after AbleCraft's 30 s cap). A wait that gets no answer at all could not be produced: even with the wait sent without a request id, the `--mcp` bridge answered after 30 s, so the daemon thread and the missing-answer count (this finding's own part) were never exercised. Stays not verified; a test that feeds the waiter a bridge that never answers would prove it.
- **To verify (test):** 2026-12-21 06:20 UTC, `python tools/mcp-check-test.py`: runs mcp-check.py against a stand-in AbleCraft whose `--mcp` bridge never answers wait_for_change (case never_answers): the check ends after about 35 s and prints FAIL naming wait_for_change. Seen failing without each part of the fix: with the missing answer not added to the failures it printed PASS, and with the waiter thread not a daemon and the second process not killed the check never ended (the test stops it at 150 s).

### - [x] 792. mcp-check.py passes even when a call that must be refused is carried out (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 05:25 UTC, commit `002944c5` (Cycle 3 medium review, part 8)
- **Fixed:** 2026-12-21 06:04 UTC, tools/mcp-check.py records a failure when a call that must be refused (save_set ../escape, run_command file.quit, run_command options.settings) is carried out, and when a file was written outside the MCP folder; save_project's error stays allowed. It can now be run against a .py stand-in for AbleCraft, which tools/mcp-check-test.py uses
- **To verify:** python tools/mcp-check-test.py (runs mcp-check.py against a stand-in AbleCraft that carries out the escape save and file.quit: fails without the fix, the check printed PASS)

`tools/mcp-check.py:52`: `tool()` only ignores errors for the keys in `refused` and never checks that those calls failed, so `save_set ../escape`, `run_command file.quit` and `run_command options.settings` count as fine whether refused or done. A regression that lets an assistant save to `../escape.ablecraft` outside the MCP folder, or quit, still ends in PASS (the check.ablecraft saved earlier satisfies `saved`), so the path and permission guards lose their only end-to-end check.

**Fix:** For each key in `refused`, record a failure when the call did not fail, and check that no `escape.ablecraft` was written outside `home/MCP`. Test: a run of the script with one refusal taken out of AbleCraft prints FAIL.
