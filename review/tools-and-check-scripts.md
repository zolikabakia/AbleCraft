# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(188).md`](../ISSUES(188).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [ ] 1860. An export that fails can pass the Linux check (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/linux-feature-check.sh:54`: The export is piped into `tail -1`, so its exit status is lost, its error output goes to /dev/null, and only a non-empty file is asked for. Example: `--demo3 --export x.flac` writes part of the file and then ends with status 1. x.flac isn't empty, so the script counts no failure and can end with 'all checks passed'.

**Fix:** Run the export with its output in a file, call `fail` when it ends with an error, then show the last line.

### - [ ] 1861. A hang counts as a pass in the check that an unwritable picture fails (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/linux-feature-check.sh:66`: `timeout 120 ... && fail` only fails on status 0, so the timeout's own 124, or a crash, is taken for the expected refusal. Example: `--screenshot shot.jpg` hangs. After 120 s timeout ends it with 124, `fail` isn't called, and the script says 'all checks passed'.

**Fix:** Keep the exit status and fail unless it is exactly 1. The MCP, demo, export and stress runs have no time limit at all, so give them one too.

### - [ ] 1862. On Windows the MCP check can report a failure that isn't there when an answer holds certain non-English letters (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/mcp-check.py:24`: The bridge is opened with `text=True` and no encoding, so Python before 3.15 reads AbleCraft's UTF-8 as the system code page. An undecodable byte ends the reader thread without a word. The second process on line 129 has the same problem. Example: Python 3.13 on Windows with code page 1252, and an answer with a path holding 'Á' (bytes C3 81). Byte 81 has no meaning in cp1252, so read_answers stops with UnicodeDecodeError. The check waits 90 s and ends with 'FAIL: no answer to tools/call ...' although AbleCraft answered.

**Fix:** Pass `encoding="utf-8"` to both, and make printing safe with `sys.stdout.reconfigure(errors="replace")`.

### - [ ] 1863. A click step with an extra or misspelt word doesn't stop the run, although the header says a step it doesn't know does (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/capture-popups.py:128`: Words after the third are dropped without a message, and a wrong button name is only refused by AbleCraft while the remaining steps go on. Drag and wheel steps already check their words with `held`. Example: `capture-popups.py ablecraft.exe Dark OUT 400,300,right,ctrl` does a plain right-click, saves the picture and ends with 0, so a picture of the wrong action is taken for a Ctrl-click.

**Fix:** Check `parts[2:]` with `held(step, parts[2:], ("left", "right", "middle"))` and refuse more than one.

### - [ ] 1864. When the Escape after a click isn't carried out, the run still ends well (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/capture-popups.py:135`: Its answer is thrown away, while every other step goes through `did`, which records a refusal. Example: AbleCraft answers the Escape with ok: false, so the popup stays open. The next click lands on that popup, the following pictures show the wrong thing, and the exit status is 0.

**Fix:** Send it with `did(step + " (Escape)", "ui.key", {"key": "Escape"})`.

### - [ ] 1865. A check given a wrong program path leaves its temporary home behind, with the token in its config.toml (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/ablecraft_home.py:19`: The folder is made before AbleCraft is started, and `Popen` stands outside the `try` whose `finally` removes it. tools/capture-popups.py:65 and tools/single-instance-check.py:35 do the same. Example: `python tools/mcp-check.py target/release/ablecraft` on Windows without .exe, or any path that isn't there: Popen raises FileNotFoundError and an `ablecraft-mcp-...` folder stays in the temp folder on every try.

**Fix:** Start the program inside the `try`, and end it in `finally` only when it was started.

### - [ ] 1870. mcp-check-test.py can fail now and then because two of its side-by-side checks pick the same port (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`tools/mcp-batch-undo-check.py:13`: This script uses 48500 + pid % 400 and mcp-check.py uses 48000 + pid % 900, so both can land on 48500 to 48899. The comment in mcp-check-test.py:244 says each has ports of its own. Example: mcp-check.py runs with pid 9500 (port 48500) while mcp-batch-undo-check.py runs with pid 10000 (port 48500). On Linux one stand-in can't bind and its check talks to the other. On Windows SO_REUSEADDR lets both bind and requests reach either one. The test fails although nothing is wrong.

**Fix:** Give the scripts separate ranges, or let the system pick a free port.
