# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(105).md`](../ISSUES(105).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [ ] 851. Import MIDI File puts a multi-part file's tracks in reverse order and selects the wrong one (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Note:** 2026-12-22 21:35 UTC (Fix run 7). Not reproduced on the current code: `insert_track_as` selects each new track (`self.sel.set_track`, src/app.rs), so each part goes after the one before and `first_new` names the first. `app::app_tests::a_multi_part_midi_import_keeps_the_files_order` (Drums, Bass, Lead imported with track 2 selected: in that order after it, Drums selected) passes on the unchanged import code. Nothing changed; for the next review to close or re-check.

`src/editops.rs:945`: Each `insert_track` places its track after `sel.track()`, which is not moved between parts, so each part lands above the ones before; `first_new` then names the last part. Importing Drums, Bass, Lead with track 2 selected gives Lead, Bass, Drums with Lead selected.

**Fix:** Move the selection to each new track after inserting it (as `separate_stems` does), or insert at an index that goes up by one. Test: a 3-part import with track 2 selected gives Drums, Bass, Lead in order with Drums selected.

### - [ ] 920. Paste Time changes automation before the paste point on a lane with points after it (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Note:** 2026-12-23 02:55 UTC (Fix run 8). Held back this run, but the shared framing rule that fixed #850 (`frame_piece` in `paste_piece`) covers it too: `model::time_tests::a_pasted_piece_leaves_an_existing_lane_alone_outside_it` checks its case (part 2). Left open for the next review to check and close.

`src/model.rs:3924`: `insert_time_in` puts a held point at `at`, but `paste_piece` then deletes every point in [at, end), that one too, so the segment from the previous point runs to the piece's first value. Volume (0,0)->(32,1), Copy [24,28), Paste at 16: beat 8 goes from 0.25 to 0.375; on Main's tempo lane timing before the paste changes. (#811's area; held back with #850.)

**Fix:** Keep a point at at-ε holding the old value for existing lanes too, or remove only points strictly after `at`. Test: automation before the paste point is unchanged.

### - [x] 921. Moving a track out of a nested group splits the outer group's run of tracks (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 09:10 UTC. A track leaving a group goes after the outermost group it leaves (the one just inside where it goes) instead of after the group it was in, so an outer group's members stay in one run (`Song::set_group`, src/model.rs).
- **To verify:** `model::routing_tests::leaving_a_nested_group_keeps_the_outer_group_in_one_run` (O holding I {A, B} and C: B taken to the top level goes after C, not between A and C; checked to fail with the old anchor).

`src/model.rs:2936`: With gid None (or a far ancestor) `set_group` anchors after the old inner group, still inside the outer group's run: O, I, T(top level), U(in O). Group drawing, folding and `move_track_block` need members in one run.

**Fix:** When leaving, anchor after the outermost group being left. Test: set_group(T, None) puts T after U.

### - [x] 922. After Consolidate a same-sized clip on another track can end up selected (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 09:15 UTC. Consolidate remembers the tracks it joined and picks the new clip among them only (`App::consolidate`, src/editops.rs).
- **To verify:** `arrange::time_selection_tests::consolidate_picks_its_own_new_clip` (a clip at 0..8 on track 0, track 1's two clips consolidated over 0..8: track 1's new clip is selected; checked to fail, picking track 0's, with the old search).

`src/editops.rs:875`: The selection takes the first clip anywhere with the same start and length, not only on the consolidated tracks; the next edit hits that clip.

**Fix:** Search only the consolidated tracks. Test: an equal clip on track 0 isn't picked after consolidating track 3.
