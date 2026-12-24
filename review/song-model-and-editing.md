# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(36).md`](../ISSUES(36).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)
- **Decision:** The person's decision (2026-12-24): slices go plain - Slice to New MIDI Track makes its track with `insert_plain_track` (the kit only), as stems do; Convert to MIDI and MIDI import keep the default MIDI track. #265's test is rewritten to match (review/solutions.md #810).

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)
- **Fixed:** 2026-12-24 01:36 UTC. The person decided slices go plain: Slice to New MIDI Track makes its track with insert_plain_track (as stems, #779), so the saved default MIDI track's effects, level, pan and routing stay off the slices; the kit is put in with put_device, so there is still one instrument (#265). Convert Drums/Melody/Harmony and MIDI import keep the default track, as decided. #265's test rewritten to match
- **To verify:** app::app_tests::slicing_makes_a_plain_track_with_one_instrument (default MIDI track saved with Subtractive Synth + Room Reverb, -6 dB, 30 % L, Sends Only: the slices' track has exactly drum_kit and a new track's level, pan and output; with insert_track back it fails, [drum_kit, room_reverb]); the full suite passes (1122)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [x] 981. Duplicate Loop changes how a clip envelope sounds when a bent segment runs past the loop end (#665 again: its fix covers the time edits) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-24 01:18 UTC. As review/solutions.md: AutoLane::rebend(pts, orig) sets each point's curve from the original lane (piece_curve between the beats a point and the next stand for); duplicate_loop builds its new point list with the original beat of each point beside it and rebends it from the lane as it was; piece_of uses rebend too (the same curves as before). Same family, not changed here: consolidate_midi samples clip envelopes with curve 0 between its points, and frame_piece's (at-1e-6, v_in, 0) point doesn't rebend the point before it
- **To verify:** model::routing_tests::duplicate_loop_keeps_a_bend_that_runs_past_the_loop_end (both cases: first half and new half within 0.03 of the loop as it was; without the rebend call it fails, 0.815 against 0.701 at beat 4); the other duplicate_loop tests and the full suite pass (1119)

`src/model.rs:2075`: Duplicate Loop cuts the envelope at `e` but leaves the last kept point's `curve`, and the copied points keep theirs; the bend now covers a shorter span, so the shape changes in both halves.

**Fix:** Set the kept point's curve to `l.piece_curve(p.beat, e)` before pushing the point at `e`, and the same for the last copied point; one helper shared with the time edits.
