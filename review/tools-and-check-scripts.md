# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 111. `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-06 21:36 UTC, on top of commit `d1496dd`. `remove-unused-files.ps1` no longer looks for the soundcraft-dsp modules (they are gone), so nothing can be listed by a stale pattern.

`tools/remove-unused-files.ps1:39`: the five module files it looks for are already gone, and its
pattern does not see `pub(crate) mod x;`, `pub(super) mod x;` or `#[cfg(..)] mod x;` as a
declaration, so a file brought back that way would be listed as unused and deleted by `-Apply`.
`:44`'s `Substring($app.Length + 1)` also throws on paths `Resolve-Path` returns for a network share.

**Fix:** drop the soundcraft-dsp part, or match
`^\s*(#\[[^\]]*\]\s*)*(pub(\([^)]*\))?\s+)?mod\s+$m\b`; use `Resolve-Path -Relative` or
`.ProviderPath` for display.

### - [x] 112. The packaging and check scripts leave temporary folders behind (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:13 UTC, on top of commit `d57bb02`. The AppImage and macOS packaging scripts take their temporary folder away however they end (trap ... EXIT), and the four Python checks remove their temporary AbleCraft home in their finally, once the app has closed.

`tools/package-macos.sh:23` and `tools/package-appimage.sh:14` never remove their `mktemp -d`
folders (a full app copy each run), and the Python checks (`mcp-check`, `mcp-batch-undo-check`,
`single-instance-check`, `capture-popups`) leave their temporary AbleCraft homes.

**Fix:** `trap 'rm -rf "$WORK"' EXIT` in the shell scripts, `shutil.rmtree(home, ignore_errors=True)`
in each Python script's `finally`.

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

### - [x] 315. capture-popups passes any extra word in a wheel step as a key flag (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-06 21:36 UTC, on top of commit `d1496dd`. capture-popups' wheel step takes only ctrl, shift and alt and stops on anything else; the docstring lists every step kind.

`tools/capture-popups.py:84`: `wheel:...,crtl` sends `{"crtl": true}` and the Ctrl-zoom silently doesn't happen; `unit` overwrites the request's `unit`. The docstring lists only drag, click, keep and cmd steps.

**Fix:** accept only ctrl, shift and alt and stop on anything else; document every step kind.

### - [x] 436. remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-06 21:36 UTC, on top of commit `d1496dd`. `remove-unused-files.ps1` shows paths with `Resolve-Path -Relative`, right at a drive root or on a share.

`tools/remove-unused-files.ps1:44`: `$_.Substring($app.Length + 1)` assumes `$app` has no trailing separator, but `Split-Path -Parent` of `F:\tools` returns `F:\`, so the list shows `endor\crates\foo-1.0.0` and the person is asked to approve deleting paths that look wrong.

**Fix:** use `Resolve-Path -Relative` (the script already changes to the repository folder), or trim a trailing `\` from `$app`.
