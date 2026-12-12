# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(96).md`](../ISSUES(96).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 560. mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again) (Medium)

- **Status:** Fixed in part, see #590
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 13:10 UTC, on top of commit `289c039`. mcp-check.py's waiter thread is a daemon and the other process it starts is killed after the wait; a wait_for_change with no answer, an error or no change seen is counted as a failure.
- **Note:** 2026-12-11 13:45 UTC. Tried against the release build: the check no longer hangs and ends, but it printed 'wait_for_change answered after 20.0 s: Nothing changed while waiting.' and PASS - no change seen still passes (#590).

`tools/mcp-check.py:107`: the waiter thread's readline (line 100) blocks with no time limit and the thread isn't a daemon, and after `th.join(30)` a missing answer is only printed (lines 108-109), never added to `failures`. A bug that stops `wait_for_change` from noticing the tempo change prints `wait_for_change answered after 0.0 s: None` and then PASS, and the interpreter never exits because the thread is still in readline, so CI or the person running it waits forever.

**Fix:** Make the thread a daemon (or kill `other` after the join), add `wait_for_change` to `failures` when it gave no answer, an error or no `what`, and end the `other` process.

### - [ ] 636. single-instance-check.py still ends with a traceback instead of FAIL when the hand-over fails (#568 again) (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:46 UTC, commit `715c493` (medium review of part 8)

`tools/single-instance-check.py:50`: `subprocess.run(..., timeout=30)` raises `TimeoutExpired` if the second copy doesn't hand over and stays open, and the `call()`s at `:55` and `:60` raise `OSError` if the first copy died after the hand-over; neither is caught, against the comment's #568 promise of never a traceback. Example: a regression where the second launch opens its own window ends after 30 s in a `TimeoutExpired` traceback with no FAIL line.

**Fix:** catch `subprocess.TimeoutExpired` and `OSError` around these calls and print FAIL.
