# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(200).md`](../ISSUES(200).md).

### - [x] 1651. The Device Reference on GitHub is out of date, though its first lines say it always matches the program (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Written again from the devices, and a test compares the two from now on.
- **To verify:** `docs::tests::the_written_reference_matches_the_devices`

`src/docs.rs:131`: `write_reference` runs only by hand, and nothing compares docs/devices.md with `device_reference()`. Example: Open docs/devices.md, which docs/README.md points readers to. Grain Studio and Grain Stream are missing, and the LFO modulator lacks Width, Jitter, Smooth, Offset and Steps, all of which the program has.

**Fix:** Write the file again, and add a test that fails when the two differ.

### - [x] 1663. A test's description stands over the wrong test (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:56 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. Moved over `the_check_catches_bad_notes_and_offsets`, and the first test described by what it checks.
- **To verify:** reading `src/stress.rs` (comments only)

`src/stress.rs:1328`: The comment about "a note of no length or before the clip, and an arrangement clip with a NaN offset or fade" is above `the_check_catches_damage_the_fuzz_used_to_miss`, which checks Send lanes, duplicate device ids and NaN in the mixer. Example: Someone looking for the test of bad notes and offsets reads the comment, opens the wrong test and finds no such check there. They may conclude that it is missing and write it again.

**Fix:** Move it to `the_check_catches_bad_notes_and_offsets` (line 1372), which has none, and describe the first test by what it checks.

### - [x] 1677. A leftover comment describes the wrong function and says the opposite of what the code does (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The two lines that described something else are gone.
- **To verify:** reading `tools/ablecraft-setup.iss` (comments only)

`tools/ablecraft-setup.iss:217`: Lines 217-218 ("-1, 0 or 1 ... a pre-release part after '-' is left out") now stand above `TakePart`, while `CompareVersions` further down does compare pre-release parts (#563). Example: Someone changing the version comparison reads that pre-release parts are left out and relies on it or "restores" it, which brings back the wrong update and downgrade question of #563.

**Fix:** Delete those two lines.

### - [x] 1678. The comment "GitHub issue bodies hold 65536 characters" sits behind the end of the `FIRST` lint list, where it makes no sense (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The comment stands over `LIMIT`, which it is about.
- **To verify:** reading `.github/review-report.py` (a comment only)

`.github/review-report.py:28`: It explains `LIMIT = 60000` on line 20, which now has no explanation. Example: Someone raises LIMIT to show more findings, not seeing why it is 60000. The report passes 65536 characters, `gh issue edit --body-file` is refused, and the Review job fails without updating the fix list.

**Fix:** Move it to the `LIMIT` line.

### - [x] 1712. A comment in the Feature Showcase describes a device that isn't there (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 04:13 UTC. The comment names Strum and Chorus.
- **To verify:** reading `src/demo.rs` (a comment only)

`src/demo.rs:114`: It says the Rhodes track has 'a Chord effect adding a fifth on top', but the code below adds only Strum, Electric Piano and Chorus, and no `midi_chord` device appears in the file. Example: Someone checking which devices the Showcase covers reads the comment and takes the Chord effect as shown, while the built Set has none on any track.

**Fix:** Change the comment to name Strum and Chorus, or add the Chord effect if it was meant to be shown.

### - [x] 1726. The new hosts_any(song) (src/main.rs:372-379, one caller at :345) does what model::has_hosted(song) already does (src/model.rs:4765, through missing::uses_plugins, src/missing.rs:389): both ask whether any track, return or Main holds a hosted plug-in, inside racks and kit returns too (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:12 UTC, commit `5d937348` (Cycle 19 duplicate and filler check)
- **Fixed:** 2027-01-01 04:13 UTC. `--export` asks `model::has_hosted`; `hosts_any` is gone.
- **To verify:** the `cli_tests::an_export_...` tests, `an_export_names_the_plug_in_that_didnt_load` among them

`src/main.rs:373`: Example: About 9 lines of shipped code that must be kept in step with has_hosted; #1010 removed the same kind of copy before. A change to what counts as hosted or nested would have to be made twice, or --export would wait for the plug-in scan by a different rule than the rest of the app.

**Fix:** Call model::has_hosted(&mix) at main.rs:345 and delete hosts_any with its doc comment.

### - [x] 1727. The same six-frame pointer gesture (move to a point, press, one move, an empty frame, release, an empty frame) is written out four times in new tests: src/arrange.rs:4127-4132, the local closure `flick` at src/arrange.rs:4205-4213, src/view_tests.rs:488-493, and as an event list at src/view_tests.rs:552-554. testui::Harness has drag() (src/testui.rs:136), but that moves in eight steps, so it can't stand in (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:12 UTC, commit `5d937348` (Cycle 19 duplicate and filler check)
- **Fixed:** 2027-01-01 04:13 UTC. `Harness::flick`, used in all four places.
- **To verify:** `arrange::menu_delete_tests::a_quick_flick_begins_where_it_was_pressed` and the other three tests that use it

`src/arrange.rs:4127`: Example: About 24 lines of repeated test code, roughly 10 fewer with the helper. The next test of a press or a quick flick will copy it again, and a change to how the harness sends events has to be made in each copy.

**Fix:** Add Harness::flick(from, to, view) beside drag() with these six frames, call it in all four places and drop the local closure.

### - [x] 1728. a_new_patch_is_where_a_control_goes_back_to (src/playback_tests.rs:746-755) repeats the ten set-up lines of a_plug_ins_control_goes_back_to_its_own_value (src/playback_tests.rs:689-698) line for line: a steady(1) Set with quant 0, a stereo_utility turned into the stand-in plug-in, its first control at 0 picked, an envelope at 0.9 on it in slot 0, fix, Rt::new (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:12 UTC, commit `5d937348` (Cycle 19 duplicate and filler check)
- **Fixed:** 2027-01-01 04:13 UTC. `stand_in_driven`, used by both tests.
- **To verify:** `playback_tests::a_plug_ins_control_goes_back_to_its_own_value` and `a_new_patch_is_where_a_control_goes_back_to`

`src/playback_tests.rs:746`: Example: Ten identical lines in two tests, about 7 fewer with the helper; a change to the stand-in plug-in's set-up has to be made in both.

**Fix:** One helper beside steady(), e.g. fn stand_in_driven() -> (Song, Rt, u64, usize) giving the Set, the engine, the track's uid and the control's index, with stand_in::register() inside it; both tests call it.

### - [x] 1729. The new a_changing_tempo_leaves_no_jump_in_an_audio_clip builds its tempo lane by hand (src/playback_tests.rs:934-939): a point maker `pt`, and `norm`, which finds a tempo's lane value by trying up to a million values. model::tempo_lane (src/model.rs:952, for tests) takes (beat, BPM, curve) and uses tempo_to_norm (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:12 UTC, commit `5d937348` (Cycle 19 duplicate and filler check)
- **Fixed:** 2027-01-01 04:13 UTC. The lane comes from `model::tempo_lane`; `pt` and `norm` are gone.
- **To verify:** `playback_tests::a_changing_tempo_leaves_no_jump_in_an_audio_clip`

`src/playback_tests.rs:934`: Same kind as #1317, in code written since. Example: Saves only about 4 lines, but it also removes a brute-force inverse of norm_to_tempo that repeats tempo_to_norm and runs three times for every lane built.

**Fix:** S.master.auto = vec![crate::model::tempo_lane(&[(0.0, 120.0, 0.0), (30.0, 120.0, 0.0), (30.0 + over, 140.0, 0.0)])]; and delete `pt` and `norm`.

### - [x] 1730. The doc comment of the new test helper heard_at (src/convert.rs:521-523) says 'placed at `offset` for `len` beats or in a slot', but the function has no `len`: its parameters are c, offset, beats and of (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:12 UTC, commit `5d937348` (Cycle 19 duplicate and filler check)
- **Fixed:** 2027-01-01 04:13 UTC. Reworded as proposed.
- **To verify:** reading `src/convert.rs` (a comment only)

`src/convert.rs:521`: Example: Whoever reads or extends the groove tests looks for a length parameter that isn't there. Comment only, no lines saved.

**Fix:** Reword it to 'over the first `beats` that `c` plays from `offset` on (0 in a slot)'.
