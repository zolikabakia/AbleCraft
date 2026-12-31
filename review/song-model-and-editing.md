# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 1369. Chop repeats a note's whole pitch bend, slide or pressure curve in every part instead of cutting it up (Medium)

- **Status:** Open
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)

`src/transform.rs:131`: The curves are stored as 0..1 through the note, and each part is a plain copy with a shorter length. Strum (line 100), Span (line 211) and Glue (line 187) also change `len` directly, so they squeeze or stretch the curve. Example: Draw a bend from 0 to +12 semitones over a one-beat note and Chop it into 4 parts. Each quarter glides the full octave, so the rise is heard four times. It should climb 3 semitones in each part.

**Fix:** Use `Expr::split` for Chop and `Note::cut_to` where a note gets shorter, as the editor does since #1131, and rescale the points where one gets longer.
