# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

### - [x] 1757. The description of `publish` stands on the wrong function (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The comment stands above `publish` again. (A comment: nothing to run)
- **To verify:** reading `src/engine.rs` at `Rt::publish`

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

### - [ ] 1872. a_take_begun_while_playing_keeps_what_was_played (lines 716-730) repeats the Set-up of takes_land_where_they_were_played (lines 571-586): the rec-1506 TestDir, an empty Song at 120 BPM, app.path, driver_comp_ms/record_quant at 0, the MIDI, audio and other tracks, arming, monitor, delay_ms and the spectral_blur device (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:55 UTC, commit `bdd3d5e2a` (Cycle 20 duplicate and filler check)

`src/recording_tests.rs:716`: Only a comment differs. Example: About 14 lines of set-up are kept twice; a change to how a recording test is set up has to be made in both, or the two tests stop testing the same situation.

**Fix:** Add one helper in this file, e.g. fn played_to_the_click(dir: &TestDir, delay: f32, latent: bool) -> (App, usize, usize, usize), holding these lines up to and including the spectral_blur line. Call it in both tests and keep what follows (loop, quant, slot, fix, finish_edit, rebuild_at) where it is.

### - [ ] 1873. The code that finds the clicks in a recorded take (quiet counter, threshold 0.02, gap of 6,000 samples, filter_map, collect) is written three times: lines 675-680, 802-807 and 908-914 (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:55 UTC, commit `bdd3d5e2a` (Cycle 20 duplicate and filler check)

`src/recording_tests.rs:802`: Only the source of the samples and the conversion from sample index to beat differ. Example: The click detector is kept in three copies, two of them new; a changed threshold or gap in one makes the tests disagree about what a click is. Saves about 8 lines.

**Fix:** Add fn hits(x: impl IntoIterator<Item = f32>) -> Vec<usize> returning the sample index of each click, and have each place map the indexes to beats (from + i / 24_000, beat_after(...), i / 24_000).

### - [ ] 1874. answer() and answered() (lines 9-22) are copies of the two helpers in src/files_tests.rs:10-24, down to the comment. files_tests takes &Path instead of PathBuf, and its answered() also calls app.finish_edit() (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:55 UTC, commit `bdd3d5e2a` (Cycle 20 duplicate and filler check)

`src/outside_tests.rs:10`: Example: About 14 lines for answering a file dialog in a test are kept twice; a change in how dialogs are shown or answered has to be made in both files.

**Fix:** Keep one pub(super) pair in src/picks_tests.rs, which outside_tests already imports from and which is a sibling module of both, with answer taking impl Into<PathBuf>. Leave finish_edit out of the shared answered() and call it after answered() at the three places in files_tests (lines 75, 99, 117) and at line 147, so neither file's tests change. Then drop the unused Answer imports.

### - [ ] 1875. Making a playable plug-in from a Device (fx::create, set_param for every parameter of d, prepare(48_000.0, 480, 2)) is the same 5 lines in three new tests: src/panel_tests.rs:498-502, src/panel_tests.rs:532-536 and src/interface_tests.rs:421-425. effect_tests::device is close but is private to that file, takes a list of settings rather than a Device, and prepares for 512 frames (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:55 UTC, commit `bdd3d5e2a` (Cycle 20 duplicate and filler check)

`src/panel_tests.rs:498`: Example: 15 lines where 3 and one helper would do (about 6 saved); the next test that compares a display with the sound is likely to copy them again.

**Fix:** Add pub(super) fn plugin_of(d: &Device) -> Box<dyn Plugin> with these lines to src/picks_tests.rs, which both files already import from, and use let mut p = plugin_of(&d); in all three places.
