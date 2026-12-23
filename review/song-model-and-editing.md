# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(66).md`](../ISSUES(66).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [ ] 850. Paste Time and Duplicate Time change automation outside the range when the lane has no point after the paste point (#811 again: its fix covers new lanes) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/model.rs:3892`: `insert_time_in` holds the gap only when `after` is true, and `paste_piece` adds held end points only for a lane it creates (#811). A Volume lane with points at 0 and 8 holding 0.5; Paste Time at 16 of a piece ending at 0.9: beats 8-16 ramp, and after 24 the lane holds 0.9 forever.

**Fix:** In `paste_piece`, for an existing lane with no point at or after `at`, add a point just before `at` and one at `end` at the lane's old value (taken before the paste), as for a new lane. Test: the case above holds 0.5 before and after the piece.

### - [ ] 851. Import MIDI File puts a multi-part file's tracks in reverse order and selects the wrong one (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Note:** 2026-12-22 21:35 UTC (Fix run 7). Not reproduced on the current code: `insert_track_as` selects each new track (`self.sel.set_track`, src/app.rs), so each part goes after the one before and `first_new` names the first. `app::app_tests::a_multi_part_midi_import_keeps_the_files_order` (Drums, Bass, Lead imported with track 2 selected: in that order after it, Drums selected) passes on the unchanged import code. Nothing changed; for the next review to close or re-check.

`src/editops.rs:945`: Each `insert_track` places its track after `sel.track()`, which is not moved between parts, so each part lands above the ones before; `first_new` then names the last part. Importing Drums, Bass, Lead with track 2 selected gives Lead, Bass, Drums with Lead selected.

**Fix:** Move the selection to each new track after inserting it (as `separate_stems` does), or insert at an index that goes up by one. Test: a 3-part import with track 2 selected gives Drums, Bass, Lead in order with Drums selected.

### - [ ] 852. Insert MIDI Clip's frozen-track check can look at another track than the one that gets the clip (#780 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/actions.rs:183`: In the Session View an empty selected slot on a non-MIDI track makes `target` that slot's track; the insert then falls to the third branch, which uses `self.sel.track()`, never checked. A frozen selected MIDI track gets the clip. (The frozen-track family rule in review/solutions.md, #815/#838, covers this path too.)

**Fix:** Check the track each branch actually uses (the shared `clips_locked`/`no_clips_here` at the top of `new_midi_clip`). Test: the case above adds no clip to the frozen track.
