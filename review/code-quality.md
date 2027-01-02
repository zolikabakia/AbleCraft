# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(77).md`](../ISSUES(77).md).

### - [ ] 1918. It still says 113 built-in devices, while the recording holds 115 (230 runs, two each) (Low)

- **Status:** Open
- **Found:** 2027-01-02 12:03 UTC, commit `663eea4ba` (Validation of the fixes of 2027-01-02)

`docs/AUDIO-MATHS.md:9`: Example: Someone counts the devices covered by the golden test and finds two fewer than are recorded (Grain Stream and Grain Studio came on 2026-12-07).

**Fix:** 115.
