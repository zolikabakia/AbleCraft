# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(62).md`](../ISSUES(62).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 809. Separate Stems that fails partway says nothing changed, but track names and the picked clips have moved (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)
- **Fixed:** 2026-12-22 11:44 UTC. `separate_stems` keeps the Set, the selection and the edit marks from before its loop and puts them all back when a stem fails, and deletes the stem files already written (`src/editops.rs`; `Selection` is now `Clone`, `src/selkeep.rs`).
- **To verify:** `app::app_tests::a_stem_failing_late_puts_names_picks_and_files_back` (fails on the old rollback: "2 Bass" had become "5 Bass").

`src/editops.rs:740`: Each `insert_plain_track` goes through `Song::add_track`, which renames later tracks still named by their number ("3 Bass" becomes "4 Bass"), and through `sel.track_inserted`, which moves picked clips' track numbers. The rollback only removes the new tracks, so neither is put back, and stems already written stay on disk. Separate Stems on 2 Vox with the disk full at the third stem: "3 Bass" is now "5 Bass" and clips picked on track 3 point at track 5; since `changed()` already ran, the half-undone state is kept as an undo step.

**Fix:** Roll back through `App::delete_track`'s path (names and selection follow), or snapshot the Set and selection before the loop and restore them; delete the stem files written.

### - [ ] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [x] 811. Paste Time into a track with no lane for a pasted target ramps after the piece instead of returning to the control's value (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)
- **Fixed:** 2026-12-22 11:51 UTC. `paste_piece`: a lane made for the paste holds the control's own value right up to the piece and returns to it right after (points at the piece's start and end), as an existing lane's held gap does; before, its two flat end points made ramps from beat 0 into the piece and from the piece's end to beat 16 (`src/model.rs`).
- **To verify:** `model::time_tests::a_pasted_piece_in_a_new_lane_returns_to_the_controls_value` (fails without the fix: the lane ramps before and after the piece).

`src/model.rs:3896`: `ensure_auto` makes the new lane flat with its end point at `max(end, 16)`, and since the lane didn't exist `insert_time` left no held point at `end`. With `end < 16` the line runs from the piece's last value to the static value at beat 16: beats 0-4 of a Volume lane rising to 1.0 pasted at beat 4 into a track with the fader at 0.5 slide from 1.0 to 0.5 over beats 8-16.

**Fix:** After making a new lane in `paste_piece`, add a point at `end` holding the control's current value.

### - [x] 812. Consolidating audio under a bent tempo segment that crosses the range start renders at a straightened tempo (#665's fix not applied here) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)
- **Fixed:** 2026-12-22 11:58 UTC. `render_audio_range`: the point put at the range's start of the shifted tempo lane takes the bend of the part of its segment left (`piece_curve`, worked out before the earlier points are dropped), as #665's fix does elsewhere (`src/editops.rs`).
- **To verify:** `editops::tests::consolidating_under_a_bent_tempo_segment_keeps_its_bend` (fails with a straight start point: beats 6 and 10 land at a ratio of 0.635, not 0.6).

`src/editops.rs:857`: The shifted tempo lane gets a new point at 0 with `curve: 0.0` and keeps the next point's place, so the rest of the bent segment plays straight, while the clip's length and `warp_pins` are measured on the bent lane. A lane from 120 to 60 over beats 0-16 bent 0.8, consolidated over 4-12: the render follows a straight line, the clip is cut short or padded, and the pins misplace the beats.

**Fix:** Give the inserted point `curve: l.piece_curve(at, next.beat)`, worked out before the retain, as `delete_time_in` and `piece_of` do (#665).
