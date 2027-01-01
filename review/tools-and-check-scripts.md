# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(200).md`](../ISSUES(200).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 1665. The Linux feature check can say "all checks passed" although an MCP call was refused (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The check fails on a reply with an `error` too. It also checks now that a picture that can't be saved is a failure (#1654).
- **To verify:** `packaging_tests::the_linux_check_sees_a_refused_call` (Linux), with a stand-in for AbleCraft

`tools/linux-feature-check.sh:38`: It only looks for `"isError":true`, but a JSON-RPC error reply (`"error":{...}`) also has `"jsonrpc":"2.0"`, so it counts as one of the six good replies. Example: `add_track` or `add_clip` is renamed, or its arguments are refused at the protocol level, and is answered with `{"jsonrpc":"2.0","id":3,"error":{...}}`. There are still six JSON-RPC lines and no isError, and linux.ogg and linux.ablecraft are still written from the remaining Set, so the script exits 0.

**Fix:** Also fail when a reply has an `"error"` member, as tools/mcp-check.py does.

### - [x] 1666. The check's own `[level 0-3] [confirm 0/1]` arguments give a false FAIL for anything but level 3 with confirm 0 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The level and confirm arguments are gone: the check is of the full level, and anything after the program is refused with the usage line.
- **To verify:** `tools/mcp-check-test.py` (run by hand: `python tools/mcp-check-test.py`), its case `right` with a level after the program

`tools/mcp-check.py:78`: `tool()` counts every refused call as a failure except a fixed list, whatever level was asked for, and the saved file is always expected. With confirm 1, calls wait for a person to click Allow. Example: `python tools/mcp-check.py ablecraft.exe 0` runs against a correct AbleCraft. Read only properly refuses set_tempo_key, add_track, transport, save_set and more, and the script ends with `FAIL: set_tempo_key, add_track, ...` and exit 1. In the other direction, an edit wrongly carried out at level 0 is not reported as a failure.

**Fix:** Work out which calls must be refused from `level` (and expect no saved file below 3), or drop the two arguments.

### - [x] 1667. The MCP check can end in a Python traceback instead of its verdict, losing the failures it already collected (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. A bridge that closes early, a write into it that fails and one that doesn't end all give a verdict that names what had failed before (`give_up`).
- **To verify:** `tools/mcp-check-test.py` (run by hand: `python tools/mcp-check-test.py`), its cases `stays_open` and `dies`

`tools/mcp-check.py:181`: `bridge.wait(timeout=10)` raises TimeoutExpired when the bridge doesn't end after its input closes. In the same way, `bridge.stdin.write` in `send` (line 44) raises BrokenPipeError or OSError when the bridge has died between two calls. Example: `ablecraft --mcp-stdio` regresses so that it keeps running after end of input, and `wait_for_change` also failed earlier. The script stops on line 181 with a TimeoutExpired traceback, so neither the `FAIL: ...` line nor the wait_for_change failure is printed, and the bridge is left running.

**Fix:** Catch both; add "the bridge didn't end" to `failures` (and kill it), and turn a failed write into the "bridge closed" FAIL.

### - [x] 1668. A failed `initialize` is not counted as a failure (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. A refused `initialize` fails the check.
- **To verify:** `tools/mcp-check-test.py` (run by hand: `python tools/mcp-check-test.py`), its cases `no_init`

`tools/mcp-check.py:82`: Its answer is only printed with `.get("result", {})`, so an error reply shows as `initialize: None None` and the check goes on. Example: AbleCraft answers `initialize` with a JSON-RPC error, for example after a protocol version change, but still serves tools/list and tools/call. Real assistants can't connect, yet the check prints `initialize: None None` and ends with PASS.

**Fix:** Exit with FAIL when `init` has no `result`, as the next call (tools/list) does.

### - [x] 1669. The script says it checks that the undo's answer is "Undone.", but it never does (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The check wants both calls of the batch answered, and the undo with "Undone.".
- **To verify:** `tools/mcp-check-test.py` (run by hand: `python tools/mcp-check-test.py`), its cases `undo_right`, `undo_other_words` and `undo_left_out`

`tools/mcp-batch-undo-check.py:39`: The loop only prints the text and looks at `isError`. Example: The batch's undo takes the tempo back to 100 but answers with a wrong or empty text, or the batch's list leaves out the reply to id 4. The tempo test holds and the script prints PASS, although the behaviour named in its first lines is broken.

**Fix:** For the reply with id 4, fail unless its text is "Undone."; also fail when the replies for ids 3 and 4 aren't both in the list.

### - [x] 1670. A mistyped or failed step doesn't stop the run, although the header says "A step it doesn't know stops the run" (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Each step's answer is looked at, an unknown key word is refused, a missing picture is named, and the exit code is 1 when anything failed.
- **To verify:** `tools/mcp-check-test.py` (run by hand: `python tools/mcp-check-test.py`), its cases `popups`, `popups_refused` and `popups_no_picture`

`tools/capture-popups.py:58`: The drag step silently ignores an extra word it doesn't know (the wheel step refuses one). Failed clicks, keys and commands only print False, and a missing picture only prints "no picture"; the exit code stays 0. Example: `"drag:100,100,300,100,crtl"` is run to picture a Ctrl-drag. The misspelt word is dropped, a plain drag is made and pictured, and the script ends with exit 0, so the picture shows the wrong action without a word.

**Fix:** Refuse unknown drag words as the wheel step does, and exit 1 when a call isn't ok or a picture is missing.

### - [x] 1674. The Windows program check fails a good build when its folder's path has an apostrophe (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. An apostrophe in the path is doubled, as PowerShell reads one inside quotes.
- **To verify:** `python tools/check-windows-exe.py` on a copy of a build in a folder named `It's here`: it passes, and the script before fails there

`tools/check-windows-exe.py:48`: Lines 48 and 52 put the path between single quotes in a PowerShell command without doubling the quotes inside it, so PowerShell can't read the command. Example: The build is in C:\Users\O'Brien\AbleCraft\target\release. PowerShell stops with "The string is missing the terminator" and exit 1 without starting ablecraft-cli.exe, and the script reports `FAIL: ablecraft-cli --version printed nothing in PowerShell`. The wrong-option test on line 52 then passes for the wrong reason, as the parse error also gives a non-zero exit code.

**Fix:** Use `cli.replace("'", "''")` in both commands.
