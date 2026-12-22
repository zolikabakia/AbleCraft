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

### - [x] 834. Consolidating the end of a long looping MIDI clip can give an empty clip (#750 again: its fix covers only split pieces) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 14:15 UTC, commit `602e14dd` (Cycle 5 medium review, part 5)
- **Fixed:** 2026-12-22 19:34 UTC. As review/solutions.md: `heard_part` cuts each clip Consolidate takes to the range (start and offset moved up to it, length cut at its end, the same clip), before its notes, grooves and envelopes are walked, so the 100,000-note limit counts from the range; the loop-wrap envelope walk starts at the first pass heard (`first_heard_pass`). Covers `consolidate_midi` and `consolidate_time_to_scene`, which both go through `midi_range_clip` (src/editops.rs).
- **To verify:** `editops::tests::consolidating_the_end_of_a_long_loop_keeps_its_notes` (a 1-beat loop of 64 notes placed for 2,000 beats, consolidated over 1990-2000: 640 notes and its Pan envelope; 0 notes on the old code).

`src/editops.rs:172`: `midi_range_clip` passes each overlapping clip to `arr_clip_notes` whole, with its offset at the clip's start, and the 100,000-note cap counts from that start; the loop-wrap envelope walk (from line 255) also starts at pass 0. A 1-beat loop of 64 sixteenths placed for 2,000 beats, consolidated over 1990-2000: the cap is hit near beat 1,563 and the range gets no notes; `replace_range` puts an empty clip where music played.

**Fix:** Cut each clip in `over` to `[at, end)` before walking it (move its start and offset to `at`), so the cap counts from the range. Test: consolidating the last 10 beats of that clip keeps its notes.

### - [x] 835. After Consolidate, a part from a clip with no envelope stops following the track's automation (came in with the #154/#613/#666 fixes) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 14:15 UTC, commit `602e14dd` (Cycle 5 medium review, part 5)
- **Fixed:** 2026-12-22 19:34 UTC. As review/solutions.md, with #834: over a clip without the envelope, and also where no clip plays (a gap was a straight line between its neighbours), the new envelope takes what the track plays there: its own lane's value and points, its control's value when it has no lane; Volume stays 1.0 (a clip's Volume envelope scales the track's) (`midi_range_clip`, src/editops.rs).
- **To verify:** `editops::tests::a_consolidated_part_without_an_envelope_follows_the_track_lane` (A with its own Pan, B without, a gap after, under a track Pan sweep: over B and over the gap the envelope equals the sweep; fails on the old code over B, and with the gap filling off over the gap); the earlier consolidate envelope tests pass unchanged.

`src/editops.rs:199`: Where a clip had no lane, Consolidate fills in the track's static value (`target.current_norm(self)`), and a clip envelope overrides track automation in the engine, so the new envelope pins the static pan or parameter where the track's lane used to move it. Clip A has a Pan envelope, clip B none under a track Pan sweep: after consolidating A+B, B's part sits at centre.

**Fix:** In those gaps use the track lane's value at that beat (`t.auto_lane(target).map(|l| l.value_at(beat))`), static value as fallback. Test: the consolidated part from B follows the track lane's sweep.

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

### - [x] 854. sanitize leaves out clip fades, offset, gain, transpose and detune, and never checks a frozen track's kept original (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:00 UTC. `sanitize`'s per-track tidy is now one function, `tidy_track`, which also runs on a frozen track's kept original. It now also holds a timeline clip's `offset`, `fade_in` and `fade_out` to 0..MAX_BEATS and `fade_in_from`/`fade_out_to` to 0..1, and a clip's `gain_db` to -70..24 dB (the importers' range, so imported Sets sound the same), `transpose` to -48..48, `detune` to -50..50 and `warp_bpm` to 0..999 (src/model.rs).
- **To verify:** `app::app_tests::a_sets_clip_values_load_held_in_range_frozen_original_too` (a Set file with those values out of range, on a track and in its frozen original, loads with them held; fails on the old code, and with the frozen original's tidy off).

`src/model.rs:3112`: For timeline clips it holds only `start`/`len`, not `offset`, `fade_in`, `fade_out`, `fade_in_from`, `fade_out_to`; for clips it never checks `gain_db`, `transpose`, `detune`, `warp_bpm`; it walks `all_tracks_mut()` only, never `t.frozen`. `fade_in_from: -3` from a file makes `fade_gain` return -3 (inverted, 3x louder); `gain_db: 1000` gives infinite samples and NaN in every effect after it.

**Fix:** Clamp fade levels to 0..1, fade lengths and offset to 0..MAX_BEATS, `gain_db`/`transpose`/`detune` to their UI ranges, and run the same tidy on `t.frozen`. Test: a Set with those values loads clamped, including inside a frozen original.
