# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(77).md`](../ISSUES(77).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 1870. mcp-check-test.py can fail now and then because two of its side-by-side checks pick the same port (Low)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-02 (separate reviewer), partial:** Solved on Windows (8 processes asking 3200 times never got a port twice), not on Linux. tools/control_channel.py:12 `free_ports` lets its ports go before AbleCraft listens on them, and Linux picks at random among about 14,000, so two checks that start together can still get the same one: 2 of 150 rounds of 8 scripts started at once, each picking two ports with the real free_ports, clashed in WSL. From the start times of one real run that is about 0.9 % of runs of mcp-check-test.py there; worked out for the same run, the old numbers from the process ids would have clashed in none. No test covers it: the test only asks that one call gives different ports. Fix: in mcp-check-test.py hand each case its own ports from the 200 it already asks for, in an environment variable that free_ports takes them from, and check that no two cases get the same.
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Each script asks the system for free ports (`ablecraft_home.free_ports`) instead of working them out from its process number
- **Fixed again:** 2027-01-02 13:55 UTC. `tools/mcp-check-test.py` picks the ports for all its cases at once and hands each its own 7 or more of the 200 in `CHECK_PORTS`, which `control_channel.free_ports` gives out, each once. A check started by itself asks the system as before. (The function is in tools/control_channel.py, not in ablecraft_home.) All four scripts that start AbleCraft get their ports from it
- **To verify:** `tools/mcp-check-test.py`, run several times; for the last fix: `tools/mcp-check-test.py`: the stand-in notes the ports it is started on, and the test fails when a case has one that wasn't handed to it or that another case has (seen to fail with `free_ports` not taking them, and with the same ones handed to all). Passed on Windows, and three times in a row on Linux (WSL)

`tools/mcp-batch-undo-check.py:13`: This script uses 48500 + pid % 400 and mcp-check.py uses 48000 + pid % 900, so both can land on 48500 to 48899. The comment in mcp-check-test.py:244 says each has ports of its own. Example: mcp-check.py runs with pid 9500 (port 48500) while mcp-batch-undo-check.py runs with pid 10000 (port 48500). On Linux one stand-in can't bind and its check talks to the other. On Windows SO_REUSEADDR lets both bind and requests reach either one. The test fails although nothing is wrong.

**Fix:** Give the scripts separate ranges, or let the system pick a free port.
