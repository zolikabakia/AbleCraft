# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [x] 850. Paste Time and Duplicate Time change automation outside the range when the lane has no point after the paste point (#811 again: its fix covers new lanes) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 02:49 UTC. As review/solutions.md: one framing rule for every lane in `paste_piece` (`frame_piece`): the lane's values either side of the gap are read before the piece takes its place (`value_at(at)`, `value_after(end)`; the control's own value for an empty lane), and the piece is framed by a point just before it and one at its end, unless one is there - the `new_lane`-only branch is gone (src/model.rs). Covers Paste Time and Duplicate Time on live tracks and frozen originals (both go through `paste_piece`); it also fixes #920 (held back this run).
- **To verify:** `model::time_tests::a_pasted_piece_leaves_an_existing_lane_alone_outside_it` (a flat lane with nothing after the paste point stays 0.5 around the piece; a ramp through the paste point keeps 0.25 at beat 8; Duplicate Time keeps 1 after the copy; the old code ramped to 0.3 at beat 12), and `a_pasted_piece_in_a_new_lane_returns_to_the_controls_value` (#811) still passes.

`src/model.rs:3892`: `insert_time_in` holds the gap only when `after` is true, and `paste_piece` adds held end points only for a lane it creates (#811). A Volume lane with points at 0 and 8 holding 0.5; Paste Time at 16 of a piece ending at 0.9: beats 8-16 ramp, and after 24 the lane holds 0.9 forever.

**Fix:** In `paste_piece`, for an existing lane with no point at or after `at`, add a point just before `at` and one at `end` at the lane's old value (taken before the paste), as for a new lane. Test: the case above holds 0.5 before and after the piece.

### - [ ] 851. Import MIDI File puts a multi-part file's tracks in reverse order and selects the wrong one (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Note:** 2026-12-22 21:35 UTC (Fix run 7). Not reproduced on the current code: `insert_track_as` selects each new track (`self.sel.set_track`, src/app.rs), so each part goes after the one before and `first_new` names the first. `app::app_tests::a_multi_part_midi_import_keeps_the_files_order` (Drums, Bass, Lead imported with track 2 selected: in that order after it, Drums selected) passes on the unchanged import code. Nothing changed; for the next review to close or re-check.

`src/editops.rs:945`: Each `insert_track` places its track after `sel.track()`, which is not moved between parts, so each part lands above the ones before; `first_new` then names the last part. Importing Drums, Bass, Lead with track 2 selected gives Lead, Bass, Drums with Lead selected.

**Fix:** Move the selection to each new track after inserting it (as `separate_stems` does), or insert at an index that goes up by one. Test: a 3-part import with track 2 selected gives Drums, Bass, Lead in order with Drums selected.

### - [x] 852. Insert MIDI Clip's frozen-track check can look at another track than the one that gets the clip (#780 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 02:54 UTC. As review/solutions.md: `insert_empty_midi_clip`'s own frozen check (on a track it worked out by another rule) is gone; `Track::takes_midi_clips()` (a MIDI track, frozen or not, not a group) replaces `kind == Midi` in its three branches, so each hands the exact track that gets the clip to `new_midi_clip` / `arr_new_midi_clip`, whose `refuse_new_clip` names that track (src/actions.rs, src/model.rs).
- **To verify:** `actions::frozen_insert_tests::insert_midi_clip_checks_the_track_that_gets_it` (an audio track's slot picked and a frozen MIDI track selected: the frozen one is named and left alone - the old code said 'Select an empty slot on a MIDI track'; a frozen track's slot picked with another MIDI track selected: the frozen one is named), and `insert_midi_clip_leaves_a_frozen_track_alone` (#780) still passes.

`src/actions.rs:183`: In the Session View an empty selected slot on a non-MIDI track makes `target` that slot's track; the insert then falls to the third branch, which uses `self.sel.track()`, never checked. A frozen selected MIDI track gets the clip. (The frozen-track family rule in review/solutions.md, #815/#838, covers this path too.)

**Fix:** Check the track each branch actually uses (the shared `clips_locked`/`no_clips_here` at the top of `new_midi_clip`). Test: the case above adds no clip to the frozen track.

### - [ ] 920. Paste Time changes automation before the paste point on a lane with points after it (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Note:** 2026-12-23 02:55 UTC (Fix run 8). Held back this run, but the shared framing rule that fixed #850 (`frame_piece` in `paste_piece`) covers it too: `model::time_tests::a_pasted_piece_leaves_an_existing_lane_alone_outside_it` checks its case (part 2). Left open for the next review to check and close.

`src/model.rs:3924`: `insert_time_in` puts a held point at `at`, but `paste_piece` then deletes every point in [at, end), that one too, so the segment from the previous point runs to the piece's first value. Volume (0,0)->(32,1), Copy [24,28), Paste at 16: beat 8 goes from 0.25 to 0.375; on Main's tempo lane timing before the paste changes. (#811's area; held back with #850.)

**Fix:** Keep a point at at-ε holding the old value for existing lanes too, or remove only points strictly after `at`. Test: automation before the paste point is unchanged.

### - [ ] 921. Moving a track out of a nested group splits the outer group's run of tracks (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/model.rs:2936`: With gid None (or a far ancestor) `set_group` anchors after the old inner group, still inside the outer group's run: O, I, T(top level), U(in O). Group drawing, folding and `move_track_block` need members in one run.

**Fix:** When leaving, anchor after the outermost group being left. Test: set_group(T, None) puts T after U.

### - [ ] 922. After Consolidate a same-sized clip on another track can end up selected (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/editops.rs:875`: The selection takes the first clip anywhere with the same start and length, not only on the consolidated tracks; the next edit hits that clip.

**Fix:** Search only the consolidated tracks. Test: an equal clip on track 0 isn't picked after consolidating track 3.
