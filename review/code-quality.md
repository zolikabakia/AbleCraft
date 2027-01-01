# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(119).md`](../ISSUES(119).md).

### - [ ] 1757. The description of `publish` stands on the wrong function (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/engine.rs:4259`: `render_safely` was put between that comment and `publish`, so its documentation opens with 'Writes what the screen reads...' and `publish` (line 4279) has none. Example: Someone reading the docs or hovering over `render_safely` is told that it writes the readout and only makes atomic stores, while it renders the whole block. The rule that `publish` must not ask for memory is not written at `publish`, where a later change could break it.

**Fix:** Move the first lines of the comment down to `publish`.

### - [ ] 1802. A few comments and lines no longer match the code and can mislead the next person (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/inst/duo.rs:281`: `pluck` is described as filling the whole string with noise, but it fills nothing up front; src/grain.rs:480 has a leftover first description of `ix` joined onto the real one; src/fx.rs:1191 has a field on the same line as `struct MidiFx {`. Example: Someone changing the Plucked oscillator relies on the comment that the whole string holds noise after `pluck`, reads past `ks_lo`, and gets the previous note's string instead.

**Fix:** Reword the `pluck` comment to say the noise goes in as it is first read, delete the leftover line, and put the field on its own line.
