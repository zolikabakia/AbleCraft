# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(75).md`](../ISSUES(75).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 1603. Span's Legato cuts a sounding note short at a switched-off note (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)

`src/transform.rs:217`: `span` builds its list of next starts from every target note, switched-off ones included, though Glue, Ornament and Connect leave those out (#1113). Example: Notes at beats 0 and 2 with a deactivated note at beat 1, Span > Legato on all: the note at 0 ends at beat 1 and leaves a silent beat, instead of lasting to beat 2.

**Fix:** Take the starts only from notes that are not `off`; the clip panel's Legato button (src/clippanel.rs, about line 1020) builds its list the same way.
