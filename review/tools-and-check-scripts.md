# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(76).md`](../ISSUES(76).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 310. capture-popups' startup wait can crash or not wait at all (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-06 21:36 UTC, on top of commit `d1496dd`. capture-popups waits for AbleCraft catching a closed connection too, sleeps on every failed pass, and stops with an error when it never answers.

`tools/capture-popups.py:48`: `call` raises `JSONDecodeError` (not caught as OSError) when the server closes a connection, and when `app.state` answers without `ok` the loop doesn't sleep, using up its 60 tries at once. `tools/single-instance-check.py:31` has the same pattern.

**Fix:** catch `(OSError, ValueError)`, sleep on every failed pass, and exit with an error if the loop ends without `ok`.

### - [x] 313. linux-feature-check finds nothing when run outside the repository root (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-06 21:36 UTC, on top of commit `d1496dd`. linux-feature-check runs from the repository's root wherever it is started (a path given taken from the starting folder), says when there is no AbleCraft, and fails when a check fails.

`tools/linux-feature-check.sh:8` resolves the binary from the current folder while build-linux.sh `cd`s to the root, so from `tools/` every step prints "not found" and the script still exits 0. build-linux.sh:22 prints the path relative to the root.

**Fix:** `cd "$(dirname "$0")/.."` first, as the packaging scripts do.

### - [x] 436. remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-06 21:36 UTC, on top of commit `d1496dd`. `remove-unused-files.ps1` shows paths with `Resolve-Path -Relative`, right at a drive root or on a share.

`tools/remove-unused-files.ps1:44`: `$_.Substring($app.Length + 1)` assumes `$app` has no trailing separator, but `Split-Path -Parent` of `F:\tools` returns `F:\`, so the list shows `endor\crates\foo-1.0.0` and the person is asked to approve deleting paths that look wrong.

**Fix:** use `Resolve-Path -Relative` (the script already changes to the repository folder), or trim a trailing `\` from `$app`.

### - [x] 560. mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again) (Medium)

- **Status:** Fixed in part, see #590
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 13:10 UTC, on top of commit `289c039`. mcp-check.py's waiter thread is a daemon and the other process it starts is killed after the wait; a wait_for_change with no answer, an error or no change seen is counted as a failure.
- **Note:** 2026-12-11 13:45 UTC. Tried against the release build: the check no longer hangs and ends, but it printed 'wait_for_change answered after 20.0 s: Nothing changed while waiting.' and PASS - no change seen still passes (#590).

`tools/mcp-check.py:107`: the waiter thread's readline (line 100) blocks with no time limit and the thread isn't a daemon, and after `th.join(30)` a missing answer is only printed (lines 108-109), never added to `failures`. A bug that stops `wait_for_change` from noticing the tempo change prints `wait_for_change answered after 0.0 s: None` and then PASS, and the interpreter never exits because the thread is still in readline, so CI or the person running it waits forever.

**Fix:** Make the thread a daemon (or kill `other` after the join), add `wait_for_change` to `failures` when it gave no answer, an error or no `what`, and end the `other` process.

### - [x] 568. single-instance-check.py can end with a traceback instead of FAIL (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 18:05 UTC, on top of commit `289c039`. single-instance-check.py reads a null result as 'not yet' and treats a reported path that isn't there as a mismatch (FAIL), not a traceback. The check was run against the release build and passed (the hand-over reached the running copy).

`tools/single-instance-check.py:60`: `call("app.state").get("result", {})` (line 54) gives None when the answer has `"result": null` or is an auth error, so the next `.get("set")` fails, and `os.path.samefile(opened, song)` raises when the reported path doesn't exist, so a moved Set or a null result ends the run with an AttributeError or FileNotFoundError, not FAIL.

**Fix:** Use `(call(...).get("result") or {}).get("set")`, and catch OSError around `samefile`, treating it as a mismatch.

### - [ ] 590. mcp-check.py passes when `wait_for_change` sees no change (#560's fix doesn't cover it) (Low)

- **Status:** Open
- **Found:** 2026-12-11 13:45 UTC, commit `ad874d0` (by hand, running the check against the release build while verifying #560)

`tools/mcp-check.py:119`: the wait counts as failed only when its answer is empty or an error, but an answer of 'Nothing changed while waiting.' is a text, so a wait that saw no change passes. In the run it did: the tempo was set to 99 through the first bridge while the second assistant waited, and the wait answered after its full 20 s that nothing changed, then the check printed PASS. The tempo is changed at a fixed 3 s after the waiter starts, which can be before the second `ablecraft --mcp` process has started and sent its `wait_for_change`, so the check itself can miss the change; or the wait doesn't see a change made through another assistant's connection.

**Fix:** Count 'Nothing changed' as a failure, and change the tempo only once the waiter has sent its `wait_for_change` (signal it from the thread after the initialize answer); if the wait still misses it, look at whether `wait_for_change` wakes on another connection's edit.
