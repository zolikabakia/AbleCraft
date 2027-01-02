# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(138).md`](../ISSUES(138).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 1860. An export that fails can pass the Linux check (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Each export's output goes through a file, so how it ended counts: one that ends with an error is a failure, with its last message, also when it began its file
- **To verify:** on Linux, `packaging_tests::the_linux_check_sees_a_refused_call` (an export that writes a part and ends with 1)

`tools/linux-feature-check.sh:54`: The export is piped into `tail -1`, so its exit status is lost, its error output goes to /dev/null, and only a non-empty file is asked for. Example: `--demo3 --export x.flac` writes part of the file and then ends with status 1. x.flac isn't empty, so the script counts no failure and can end with 'all checks passed'.

**Fix:** Run the export with its output in a file, call `fail` when it ends with an error, then show the last line.

### - [x] 1861. A hang counts as a pass in the check that an unwritable picture fails (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Every run of AbleCraft in the check has a time limit (CHECK_LIMIT, 20 minutes; 2 for a picture), and the picture that can't be saved must end with AbleCraft's own 1: 0, 124 (the limit) and a crash are failures
- **To verify:** the same test (a hang in the picture, in MCP and in the stress run, and a crash's 139)

`tools/linux-feature-check.sh:66`: `timeout 120 ... && fail` only fails on status 0, so the timeout's own 124, or a crash, is taken for the expected refusal. Example: `--screenshot shot.jpg` hangs. After 120 s timeout ends it with 124, `fail` isn't called, and the script says 'all checks passed'.

**Fix:** Keep the exit status and fail unless it is exactly 1. The MCP, demo, export and stress runs have no time limit at all, so give them one too.

### - [x] 1862. On Windows the MCP check can report a failure that isn't there when an answer holds certain non-English letters (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. mcp-check.py and control_channel.py read and write UTF-8 whatever the system's code page, and print what it can't show as `?`. The other scripts that start AbleCraft go through these two
- **To verify:** `tools/mcp-check-test.py` (an answer with a path in letters that code page 1252 has no meaning for), which GitHub runs

`tools/mcp-check.py:24`: The bridge is opened with `text=True` and no encoding, so Python before 3.15 reads AbleCraft's UTF-8 as the system code page. An undecodable byte ends the reader thread without a word. The second process on line 129 has the same problem. Example: Python 3.13 on Windows with code page 1252, and an answer with a path holding 'Á' (bytes C3 81). Byte 81 has no meaning in cp1252, so read_answers stops with UnicodeDecodeError. The check waits 90 s and ends with 'FAIL: no answer to tools/call ...' although AbleCraft answered.

**Fix:** Pass `encoding="utf-8"` to both, and make printing safe with `sys.stdout.reconfigure(errors="replace")`.

### - [x] 1863. A click step with an extra or misspelt word doesn't stop the run, although the header says a step it doesn't know does (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Every word of a click step is checked as those of a drag or a wheel step are: one that isn't known, or a second button, stops the run before its first step
- **To verify:** `tools/mcp-check-test.py`

`tools/capture-popups.py:128`: Words after the third are dropped without a message, and a wrong button name is only refused by AbleCraft while the remaining steps go on. Drag and wheel steps already check their words with `held`. Example: `capture-popups.py ablecraft.exe Dark OUT 400,300,right,ctrl` does a plain right-click, saves the picture and ends with 0, so a picture of the wrong action is taken for a Ctrl-click.

**Fix:** Check `parts[2:]` with `held(step, parts[2:], ("left", "right", "middle"))` and refuse more than one.

### - [x] 1864. When the Escape after a click isn't carried out, the run still ends well (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. The Escape after a click goes the way of every other step: refused, the run ends with an error
- **To verify:** `tools/mcp-check-test.py`

`tools/capture-popups.py:135`: Its answer is thrown away, while every other step goes through `did`, which records a refusal. Example: AbleCraft answers the Escape with ok: false, so the popup stays open. The next click lands on that popup, the following pictures show the wrong thing, and the exit status is 0.

**Fix:** Send it with `did(step + " (Escape)", "ui.key", {"key": "Escape"})`.

### - [x] 1865. A check given a wrong program path leaves its temporary home behind, with the token in its config.toml (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. The program is started inside the `try` that takes the temporary home away, in mcp-check.py, mcp-batch-undo-check.py, capture-popups.py and single-instance-check.py
- **To verify:** `tools/mcp-check-test.py` (each script with a program that isn't there leaves no folder behind)

`tools/ablecraft_home.py:19`: The folder is made before AbleCraft is started, and `Popen` stands outside the `try` whose `finally` removes it. tools/capture-popups.py:65 and tools/single-instance-check.py:35 do the same. Example: `python tools/mcp-check.py target/release/ablecraft` on Windows without .exe, or any path that isn't there: Popen raises FileNotFoundError and an `ablecraft-mcp-...` folder stays in the temp folder on every try.

**Fix:** Start the program inside the `try`, and end it in `finally` only when it was started.

### - [x] 1870. mcp-check-test.py can fail now and then because two of its side-by-side checks pick the same port (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Each script asks the system for free ports (`ablecraft_home.free_ports`) instead of working them out from its process number
- **To verify:** `tools/mcp-check-test.py`, run several times

`tools/mcp-batch-undo-check.py:13`: This script uses 48500 + pid % 400 and mcp-check.py uses 48000 + pid % 900, so both can land on 48500 to 48899. The comment in mcp-check-test.py:244 says each has ports of its own. Example: mcp-check.py runs with pid 9500 (port 48500) while mcp-batch-undo-check.py runs with pid 10000 (port 48500). On Linux one stand-in can't bind and its check talks to the other. On Windows SO_REUSEADDR lets both bind and requests reach either one. The test fails although nothing is wrong.

**Fix:** Give the scripts separate ranges, or let the system pick a free port.
