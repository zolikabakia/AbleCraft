# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [ ] 102. The check scripts cannot fail (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/linux-feature-check.sh:39` has no `set -e`, checks no result and ends with an `echo`;
`tools/mcp-batch-undo-check.py:45` prints "(expected 100)" but never compares;
`tools/single-instance-check.py:52` prints PASS or FAIL but exits 0 either way; `tools/mcp-check.py`
only prints the answers. A change that breaks batch undo prints `tempo after the batch: 140
(expected 100)` and still reports success.

**Fix:** count the failures and exit with 1 when there is one (wrong tempo, FAIL printed, a missing
reply, an empty screenshot).

### - [ ] 104. `single-instance-check.py` crashes with NameError when AbleCraft doesn't start (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/single-instance-check.py:37`: `state` is only set on success and the wait loop has no
`else`, so a failed start ends in `NameError: state`, hiding the cause. `tools/capture-popups.py:48`
spins 60 times without sleeping when `app.state` answers not-ok; both catch only `OSError`, not
the JSONDecodeError of a connection closed early.

**Fix:** set `state = None` first, add `else: sys.exit("AbleCraft did not start")`, sleep on every
pass, and catch `ValueError` too.

### - [ ] 110. `mcp-batch-undo-check.py` crashes on an error answer (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/mcp-batch-undo-check.py:41`: `for r in out: r["id"]` assumes a list of answers, and `:44`
assumes success. If the server answers the batch with one error object, the loop runs over the
dict's keys and raises TypeError, and the server's message is lost.

**Fix:** check `isinstance(out, list)`; otherwise print the answer and fail.

### - [ ] 111. `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/remove-unused-files.ps1:39`: the five module files it looks for are already gone, and its
pattern does not see `pub(crate) mod x;`, `pub(super) mod x;` or `#[cfg(..)] mod x;` as a
declaration, so a file brought back that way would be listed as unused and deleted by `-Apply`.
`:44`'s `Substring($app.Length + 1)` also throws on paths `Resolve-Path` returns for a network share.

**Fix:** drop the soundcraft-dsp part, or match
`^\s*(#\[[^\]]*\]\s*)*(pub(\([^)]*\))?\s+)?mod\s+$m\b`; use `Resolve-Path -Relative` or
`.ProviderPath` for display.

### - [ ] 112. The packaging and check scripts leave temporary folders behind (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/package-macos.sh:23` and `tools/package-appimage.sh:14` never remove their `mktemp -d`
folders (a full app copy each run), and the Python checks (`mcp-check`, `mcp-batch-undo-check`,
`single-instance-check`, `capture-popups`) leave their temporary AbleCraft homes.

**Fix:** `trap 'rm -rf "$WORK"' EXIT` in the shell scripts, `shutil.rmtree(home, ignore_errors=True)`
in each Python script's `finally`.

### - [ ] 307. On Windows the single-instance check hands over to the person's own AbleCraft (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/single-instance-check.py:13` says it uses a separate home, but the pipe is named only after the user (`src/single.rs:61`). With AbleCraft open, every call fails and the demo Set is sent to the person's AbleCraft, which asks about their unsaved work.

**Fix:** key the pipe name to the AbleCraft home as well, or refuse to run while the pipe exists.

### - [ ] 310. capture-popups' startup wait can crash or not wait at all (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/capture-popups.py:48`: `call` raises `JSONDecodeError` (not caught as OSError) when the server closes a connection, and when `app.state` answers without `ok` the loop doesn't sleep, using up its 60 tries at once. `tools/single-instance-check.py:31` has the same pattern.

**Fix:** catch `(OSError, ValueError)`, sleep on every failed pass, and exit with an error if the loop ends without `ok`.

### - [ ] 311. mcp-check crashes with a traceback instead of saying what failed (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/mcp-check.py:52`: `tools["result"]["tools"]` raises KeyError on an error reply, and an empty `readline()` after the bridge exits raises JSONDecodeError. #110 is the same in mcp-batch-undo-check.py.

**Fix:** check for `result` before indexing, and report an empty read as "the bridge closed" with a failing exit code.

### - [ ] 313. linux-feature-check finds nothing when run outside the repository root (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/linux-feature-check.sh:8` resolves the binary from the current folder while build-linux.sh `cd`s to the root, so from `tools/` every step prints "not found" and the script still exits 0. build-linux.sh:22 prints the path relative to the root.

**Fix:** `cd "$(dirname "$0")/.."` first, as the packaging scripts do.

### - [ ] 315. capture-popups passes any extra word in a wheel step as a key flag (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/capture-popups.py:84`: `wheel:...,crtl` sends `{"crtl": true}` and the Ctrl-zoom silently doesn't happen; `unit` overwrites the request's `unit`. The docstring lists only drag, click, keep and cmd steps.

**Fix:** accept only ctrl, shift and alt and stop on anything else; document every step kind.

### - [ ] 436. remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`tools/remove-unused-files.ps1:44`: `$_.Substring($app.Length + 1)` assumes `$app` has no trailing separator, but `Split-Path -Parent` of `F:\tools` returns `F:\`, so the list shows `endor\crates\foo-1.0.0` and the person is asked to approve deleting paths that look wrong.

**Fix:** use `Resolve-Path -Relative` (the script already changes to the repository folder), or trim a trailing `\` from `$app`.
