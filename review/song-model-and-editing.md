# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(135).md`](../ISSUES(135).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1369. Chop repeats a note's whole pitch bend, slide or pressure curve in every part instead of cutting it up (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. `Note::set_len` (shorter: cut, longer: the last value held) and `Note::part` keep a note's expression at its own speed, in Chop, Strum, Span, Glue and Quantize's ends. Every other place that sets a note's length was looked at: Arpeggiate (each step played the whole curve too), Recombine's lengths, Set Length, Legato and Crop Clip had the same fault and use them now. Dragging a note's edge and Stretch x2 / /2 still stretch the curve with the note, on purpose
- **To verify:** `limits_tests::a_notes_curve_keeps_its_speed_when_its_length_changes` (each of the ten, through the clip panel's buttons)

`src/transform.rs:131`: The curves are stored as 0..1 through the note, and each part is a plain copy with a shorter length. Strum (line 100), Span (line 211) and Glue (line 187) also change `len` directly, so they squeeze or stretch the curve. Example: Draw a bend from 0 to +12 semitones over a one-beat note and Chop it into 4 parts. Each quarter glides the full octave, so the rise is heard four times. It should climb 3 semitones in each part.

**Fix:** Use `Expr::split` for Chop and `Note::cut_to` where a note gets shorter, as the editor does since #1131, and rescale the points where one gets longer.

### - [x] 1384. Cutting an Arrangement clip less than a sixteenth of a beat from its edge leaves two clips playing over each other (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. `sanitize` leaves a clip as short as it was cut (down to a millionth of a beat); only a length of nothing or less becomes a sixteenth
- **To verify:** `limits_tests::a_short_piece_of_a_clip_stays_short` (Split just after the start and just before the end)

`src/model.rs:3536`: `sanitize` runs when every edit is committed and stretches any clip shorter than 1/16 beat to 1/16 without looking at its neighbour. `split_at_marker` accepts cuts down to 1e-6 beats, and `replace_range`, `comp_take` and Delete Time leave pieces just as short. Example: With Snap to Grid off, put the insert marker 0.02 beats after a clip's start and choose Split. The first piece is 0.02 beats long. At commit `sanitize` makes it 0.0625, so it overlaps the second piece by 0.0425 beats. The lane then breaks the no-overlap rule that `commit_now` asserts in tests, and an edit the person made exactly is changed silently.

**Fix:** Hold `a.len` to a tiny minimum (or drop slivers), or limit the stretch to the start of the next clip on the lane.

### - [x] 1385. The 'larger quantization' command makes the launch quantization smaller when it is at 8 Bars, and it can never reach 8 Bars (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. The steps reach 32 beats (8 Bars), the same choices as the control bar's
- **To verify:** `picks_tests::quantization_steps_reach_eight_bars`

`src/actions.rs:246`: `QUANTS` ends at 16 beats (4 Bars), while the control bar's `LAUNCH_QUANTS` also offers 32 (8 Bars), so `step_launch_quant` treats 32 as the 16 entry. Example: Set Launch Quantization to 8 Bars and run 'larger quantization': it becomes 4 Bars. From 8 Bars, 'smaller' jumps to 2 Bars and skips 4 Bars. From 4 Bars, 'larger' does nothing except mark an edit.

**Fix:** Add 32.0 to `QUANTS` and clamp to `QUANTS.len() - 1`, or build the list from `LAUNCH_QUANTS`.

### - [x] 1386. A MIDI track sent to an external port whose name has a hyphen can also play into one of the Set's own tracks (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. `track_by_tag` goes by the name alone only when a track's number stands before the hyphen
- **To verify:** `limits_tests::a_ports_name_is_not_a_tracks`

`src/model.rs:5967`: When no tag matches, `track_by_tag` drops everything up to the first '-' and matches the rest against track names, without checking that the dropped part was a track number. Example: The MIDI output port is called "USB-MIDI" and the Set has the default track "1 MIDI", whose bare name is "MIDI". Setting MIDI To on an instrument-less track to "USB-MIDI" falls back to the name "MIDI", so `routing_plan` sets `midi_to` to track 1. Its notes then go into track 1's instrument.

**Fix:** Use the name-only fallback only when the text before '-' parses as a number.

### - [x] 1387. Splitting a note exactly on a step in its expression gives the right half the wrong curve (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. `Expr::split` starts the right half from the last point on the cut and ends the left one on the first
- **To verify:** `limits_tests::a_note_split_on_a_step_keeps_the_step` (E and a click in the note editor, and Chop)

`src/model.rs:259`: `Expr::split` starts the second half from `value(l, f)`, which returns the value before the step, and both points sitting on the cut are filtered out. The value after the step is lost. Example: A note's pitch lane has points (0, 0), (0.5, 0), (0.5, 2), (1, 2): a jump of 2 semitones halfway. Split the note at its middle. The right half gets (0, 0), (1, 2) and slides up slowly from 0, where it played a steady +2 before.

**Fix:** Start the right half from the last point at `f` when there is one, as `AutoLane::value_after` does for automation.

### - [x] 1391. Consolidate Time to New Scene leaves frozen tracks out of the new scene without saying so (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:56 UTC. Both commands name the frozen tracks they left out, also when nothing else was there. They are not rendered into the scene: Unfreeze gives a track back the slots it had, so the clip would be lost
- **To verify:** `limits_tests::consolidating_names_the_frozen_tracks_left_out`

`src/editops.rs:622`: The loop skips every track with `frozen` set, although its doc says the scene holds what every track plays. `consolidate` skips them the same way, and with only a frozen track picked it says "No clips there to consolidate". Example: A Set has drums and a frozen bass, both playing in bars 1-8. Consolidate Time to New Scene reports "Scene 9 holds 1 clip from the arrangement". The bass slot is empty, so launching the scene plays the drums alone, and nothing said the bass was left out.

**Fix:** Render a frozen track's audio clips into the scene, or at least name the skipped frozen tracks in the message.

### - [x] 1392. Pressing Ctrl+L again on a time or clip that is already looped adds an empty undo step and clears Redo (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:46 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. See #1382: a step that changes nothing isn't made
- **To verify:** `picks_tests::an_edit_that_changes_nothing_is_no_step` (Ctrl+L twice, with Redo kept)

`src/actions.rs:108`: `loop_selected_clip` calls `changed()` in both branches without checking whether the loop differs, and `commit_now` pushes a step whenever `changed()` was called. #1166 fixed the same fault elsewhere. Example: Loop a selected clip with Ctrl+L, make an edit and undo it, then press Ctrl+L again on the same clip. Nothing in the Set changes, but the undone edit can no longer be redone, the history gains a step called "Change" and the Set is marked modified.

**Fix:** Call `changed()` only when `loop_start`, `loop_len` or `loop_on` really changes, for example with `model::moved`.
