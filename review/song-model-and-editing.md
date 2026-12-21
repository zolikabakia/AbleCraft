# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(66).md`](../ISSUES(66).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 751. Duplicate Loop on a clip that doesn't loop, with its End marker before its length, plays the never-heard part between the halves (#663's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#663's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/model.rs:2042`: The span copied is the whole length and the End marker moves by it, so the part between the old End and the length now plays between the two halves (the End-marker move came with #663's fix, commit `dcece105`). Example: a non-looping 8-beat clip with End at 4; after Duplicate Loop, length 16 and End 12: playback runs 0-4, the never-heard 4-8, then the copy of 0-4, instead of 0-4 twice.

**Fix:** For a clip that doesn't loop, use start to End as the span: copy only the notes inside it, place them right after the End marker, and move the End marker by that span; a test.

### - [ ] 752. Consolidating warped audio under a tempo lane can freeze the window: each warp pin measures from the range start (#718's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#718's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/editops.rs:793`: Each pin calls `secs_between(&self.song, at, at + b)` from the range start (added with #718's fix, commit `bbbea975`), which steps 1/16 beat at a time and looks up the lane each step; with up to 4096 pins that is quadratic, on the UI thread. Example: a 2000-beat warped range under a tempo lane: about 2000 pins x up to 32,000 steps x a linear `tempo_at`: Ctrl+J hangs the window for seconds or more.

**Fix:** Build the pins in one running pass (add seconds from the previous pin to the next) or measure only between neighbouring pins; a test that counts the lane lookups.
