# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(77).md`](../ISSUES(77).md).

### - [x] 1918. It still says 113 built-in devices, while the recording holds 115 (230 runs, two each) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 12:03 UTC, commit `663eea4ba` (Validation of the fixes of 2027-01-02)
- **Fixed:** 2027-01-02 13:55 UTC. 115. Every other 113 in docs/ is in a dated note of what was so then, and stays
- **To verify:** read docs/AUDIO-MATHS.md; `tests/golden/devices.json` has 230 entries

`docs/AUDIO-MATHS.md:9`: Example: Someone counts the devices covered by the golden test and finds two fewer than are recorded (Grain Stream and Grain Studio came on 2026-12-07).

**Fix:** 115.
