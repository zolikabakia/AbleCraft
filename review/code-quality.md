# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(119).md`](../ISSUES(119).md).

### - [ ] 1417. The doc comment of with_errors now stands above MIDI_LIMIT: MIDI_LIMIT and with_frozen (#1390, #1391) were put between the comment and its function (Low)

- **Status:** Open
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)

`src/editops.rs:603`: Example: A reader sees the MIDI file limit described as a command's closing message, and with_errors has no description.

**Fix:** Move the comment's four lines down to with_errors.
