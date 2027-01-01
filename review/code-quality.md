# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(85).md`](../ISSUES(85).md).

### - [ ] 1757. The description of `publish` stands on the wrong function (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/engine.rs:4259`: `render_safely` was put between that comment and `publish`, so its documentation opens with 'Writes what the screen reads...' and `publish` (line 4279) has none. Example: Someone reading the docs or hovering over `render_safely` is told that it writes the readout and only makes atomic stores, while it renders the whole block. The rule that `publish` must not ask for memory is not written at `publish`, where a later change could break it.

**Fix:** Move the first lines of the comment down to `publish`.
