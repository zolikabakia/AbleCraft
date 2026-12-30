# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 1194. The MCP check can still hang for good when AbleCraft stops answering (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. The bridge's answers are read by a thread of their own; one that doesn't come in 90 s ends the check with FAIL and the call's name. #560 bounded only the second assistant's wait.
- **To verify:** `python tools/mcp-check-test.py` (its case "stops_answering")

`tools/mcp-check.py:36`: `send()` reads the main bridge with a blocking `readline()` and no time limit; #560 bounded only the second assistant's wait. Example: A regression makes AbleCraft never answer `load_demo` while the bridge stays open. The script waits forever, prints no verdict, and leaves AbleCraft and its temporary home behind until someone kills it.

**Fix:** Read the bridge on a daemon thread into a queue and end with FAIL naming the method after a time limit.
