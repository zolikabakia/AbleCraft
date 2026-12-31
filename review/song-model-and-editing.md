# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(95).md`](../ISSUES(95).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 1540. Span's Legato squashes notes to almost nothing in a clip that doesn't loop and whose End marker lies past the loop's end (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/transform.rs:218`: It takes `c.length`, the loop's length, as the clip's end, while such a clip plays on to its End marker (`model::clip_end`). The generators have the same mistake in `gen_end` (line 338) and stop writing at the loop's length. Example: A 4-beat clip with Loop off and End set to 8 beats, with one-beat notes at 0, 2, 5 and 7. Span > Legato gives the note at 7 a length of max(4 - 7, 0.03) = 0.03 beats instead of 1, so the last note, which was heard, becomes a tick. Rhythm, Euclidean, Seed, Shape and Stacks fill only the first 4 of the 8 beats that play.

**Fix:** Use `crate::model::clip_end(c)` in both, and in the note lengths that Seed and Stacks cut at `c.length`.
