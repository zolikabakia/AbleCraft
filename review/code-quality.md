# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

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

### - [ ] 1811. The demo Set's 'Chords' clip has a note outside the Set's own scale (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:6318`: Its last chord is 55-58-62-67 (G minor, with a B flat), although the Set is in C Major with Scale Mode on and the chord before it uses B natural. The clip is also offered in the Clips library. Example: Open the Demo Song and look at 'Chords' in the note editor: the note at beat 6, pitch 58, is not in C Major. Snap Notes to Scale moves it to 57, which turns the chord into G-A-D-G.

**Fix:** Make 58 a 59 if the G minor chord was not intended; otherwise say so in a comment.

### - [ ] 1812. A comment says 'everything fades out over the last eight bars', but only the Pad and the Keys do (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/demo_song3.rs:209`: The Drums track has no volume lane, and its Hats clip plays at full level in bars 88-92. Example: Someone relying on the comment expects the whole mix to fade from bar 88. In fact the hats stay at full level for four bars and then stop, while the pad and keys fade to bar 96.

**Fix:** Correct the comment, or add the fade to the Drums track if the hats were meant to fade.

### - [ ] 1834. The golden test's header and `docs/AUDIO-MATHS.md` no longer say what the recording is (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/golden.rs:6`: Both say only devices moved onto craft-libs were recorded again, and the document says every other run is still the first recording, of 226 runs. Pump, Auto Wah and Stutter Repeat were recorded again in `63dafd986` for click fixes, other fix commits changed the file before that, and it now holds 230 runs. Example: Someone checking whether Pump still sounds as it did before the craft-libs move trusts the recording as the original. Its recorded values changed by up to 0.72 on 2027-01-01, and neither place says so.

**Fix:** Say that fixes re-record devices too, list those with their finding numbers, and correct the count.
