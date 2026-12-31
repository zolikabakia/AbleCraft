# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

### - [x] 1417. The doc comment of with_errors now stands above MIDI_LIMIT: MIDI_LIMIT and with_frozen (#1390, #1391) were put between the comment and its function (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)
- **Fixed:** 2026-12-31 05:59 UTC. the four lines stand above `with_errors`. A scan of every file for comments on the wrong item found three more of the kind, moved too: the timed MIDI effects' (it stood on `off_after_its_on`), a rack's playing (on `midi_only_rack`) and what makes a device an instrument (on `Device::role`)
- **To verify:** no test (comments only): read `editops.rs`, `engine.rs` and `model.rs` at those names

`src/editops.rs:603`: Example: A reader sees the MIDI file limit described as a command's closing message, and with_errors has no description.

**Fix:** Move the comment's four lines down to with_errors.

### - [x] 1488. The steps 'draw the view twice, look a widget up by its id, take its centre, click it' are written out in six new places: picks_tests.rs:105-108, 276-280, 302-305 and 311-314, limits_tests.rs:37-40, and app.rs:12990-12993. testui::Harness has click_label for labels but nothing for ids (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:36 UTC, commit `4585f069` (Cycle 17 duplicate and filler check)
- **Fixed:** 2026-12-31 05:59 UTC. `Harness::click_id` draws the view, finds the widget and clicks it; used in the six places and in four older ones like them (`clippanel.rs`, `session.rs`, `arrange.rs`, the Clear button in `picks_tests.rs`)
- **To verify:** the tests that use it, among them `app::picks_tests::an_edit_that_changes_nothing_is_no_step`

`src/picks_tests.rs:302`: Example: Each new interface test copies the same four lines. One helper saves about 12 lines net now, and four for every such test to come.

**Fix:** Add `click_id(&mut self, id: egui::Id, secondary: bool, view)` to Harness beside click_label (src/testui.rs). It draws two frames, panics naming the id when rect_of finds nothing, then calls click. Use it in the six places.

### - [x] 1489. The closure `menu` in a_rendered_track_lets_go_of_its_takes (515-526) repeats click_track_menu (app.rs:14789-14798): the same 400x1200 Harness, track_menu view, two frames, click_label with the same message, and run of app.later (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:36 UTC, commit `4585f069` (Cycle 17 duplicate and filler check)
- **Fixed:** 2026-12-31 05:59 UTC. `click_track_menu` takes the track's number and both tests use it
- **To verify:** `app::picks_tests::a_rendered_track_lets_go_of_its_takes`

`src/picks_tests.rs:515`: Only the track number (0, not 1) and a closing finish_edit differ. Example: About 9 duplicate lines. A change to how the track menu is drawn or how its later actions run has to be made in both tests.

**Fix:** Make app.rs's picked_things_tests::click_track_menu `pub(super)` with the track number as a parameter (its one caller, app.rs:14778, passes 1). Call it from picks_tests, followed by app.finish_edit().

### - [x] 1490. Two new tests build by hand the '120 BPM Set with one duo_synth MIDI track' that cycle14_tests::set(1) (engine.rs:11460) already makes: a_note_from_before_the_loop_sounds_on_every_pass (843-848) and a_chased_note_keeps_its_chance_and_velocity (887-891) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:36 UTC, commit `4585f069` (Cycle 17 duplicate and filler check)
- **Fixed:** 2026-12-31 05:59 UTC. both tests use `cycle14_tests::set` and the first its `clip`
- **To verify:** `engine::playback_tests::a_note_from_before_the_loop_sounds_on_every_pass` and `a_chased_note_keeps_its_chance_and_velocity`

`src/playback_tests.rs:843`: The first also has its own note closure (841) and clip (849-850), which cycle14_tests::clip (engine.rs:11453) makes from (pitch, start, len). note_tests.rs:33 and 38 already use both helpers. Example: About 10 lines of set-up repeated beside helpers made for it. This is the duplication #1409 removed from note_tests.rs, back in the next test file.

**Fix:** In both tests use `let mut s = super::cycle14_tests::set(1);` with track 0. In the first, keep `s.tempo = 121.0` and make the clip with super::cycle14_tests::clip("c", &[(60, 0.0, 16.0), (64, 4.0, 1.0), (67, 0.0, 4.0)], 16.0). Keep the second's own note, which sets chance and velocity range. set() also sets the launch quantization to 4, which neither test uses: both only play the Arrangement.

### - [x] 1491. The new part_at (40-48) is another hand-written measurement of one frequency without a window (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:36 UTC, commit `4585f069` (Cycle 17 duplicate and filler check)
- **Fixed:** 2026-12-31 05:59 UTC. `part_at` and `rms` are in `dsp_common::test_util`; the copies in `effect_tests`, `stems`, `oversample`, `codec_tests` and both in `fx.rs` are gone
- **To verify:** the tests that use them: `effect_tests`, `stems::tests`, `oversample`, `codec_tests`, `fx::circuit_tests`

`src/effect_tests.rs:40`: The same sum is in stems.rs:228-236 (closure `tone`) and oversample.rs:512-520. The new level (50-52) is also, line for line, the rms of fx.rs:2169-2171 and codec_tests.rs:31-33. dsp_common::test_util exists for such shared test helpers (#876), and effect_tests already takes sine from it. Example: Three copies of the frequency measurement and three of the level formula, about 15 lines more than needed. Each new sound test file adds another copy.

**Fix:** Move both into dsp_common::test_util as `part_at(x, hz, sr)` and `rms(x)`, and use them in those places. stems passes the slice [4410..n - 4410] and oversample its `tail`. Both compare only ratios of these values, so the different scaling doesn't matter. Leave the Hann-windowed ones (fx.rs `at`, inst.rs `level`) as they are.

### - [x] 1492. The doc comment 'A middle-button drag never reaches the widgets ... and the pan sees how far the pointer went while it was down' (914-915) stands on the helper ev() (916), which only wraps an event in a RawInput (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:36 UTC, commit `4585f069` (Cycle 17 duplicate and filler check)
- **Fixed:** 2026-12-31 05:59 UTC. the two lines stand above the test they describe
- **To verify:** no test (a comment only): read `widgets.rs` at `a_middle_drag_pans_and_stays_away_from_widgets`

`src/widgets.rs:914`: It describes the test a_middle_drag_pans_and_stays_away_from_widgets (925), which has no doc comment. It was already misplaced before this run. The #1321 fix removed the line directly under it and left it there. Example: The reader is told that a small event helper is the rule being tested, and the test itself doesn't say what it proves. No lines saved: a misplaced comment only.

**Fix:** Move the two lines above the `#[test]` of a_middle_drag_pans_and_stays_away_from_widgets.
