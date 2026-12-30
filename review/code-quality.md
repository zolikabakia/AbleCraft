# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(142).md`](../ISSUES(142).md).

### - [ ] 1209. A doc line about Audio Quantize sits on another test (Low)

- **Status:** Open
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)

`src/editops.rs:1531`: The doc line 'Audio Quantize keeps hand-placed warp markers and pins the hits between them (#266).' sits on the new test `slices_and_quantize_follow_what_the_clip_plays`; it belongs to `audio_quantize_keeps_hand_placed_markers` (line 1620), which has none now. Example: Comment only (the same kind as #1204).

**Fix:** Move it.
