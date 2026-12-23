# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(82).md`](../ISSUES(82).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [ ] 851. Import MIDI File puts a multi-part file's tracks in reverse order and selects the wrong one (Medium)
- **Status:** Cycle 8 review 2026-12-23 found the cause (src/editops.rs:1015): each part goes in through `insert_track`, which places the new track after the selected track, and nothing moves the selection, so every part lands at the same index and pushes the earlier ones down; `first_new` ends up on the last part. Reproduce with track 1 selected and a 3-part file (Piano, Bass, Drums): Drums, Bass, Piano. Fix as `separate_stems` does: `self.sel.set_track(TrackRef::Track(ti))` after each insert, and select the first part by uid at the end.

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Note:** 2026-12-22 21:35 UTC (Fix run 7). Not reproduced on the current code: `insert_track_as` selects each new track (`self.sel.set_track`, src/app.rs), so each part goes after the one before and `first_new` names the first. `app::app_tests::a_multi_part_midi_import_keeps_the_files_order` (Drums, Bass, Lead imported with track 2 selected: in that order after it, Drums selected) passes on the unchanged import code. Nothing changed; for the next review to close or re-check.
- **Note:** 2026-12-23 16:33 UTC (Fix run 9). Not reproduced again, the Cycle 8 cause checked: `insert_track` (`insert_track_as`, src/app.rs) ends with `self.sel.set_track(TrackRef::Track(i))`, so the selection does move to each new part and the next goes after it; `first_new` is the first part's index, which later parts (inserted after it) don't shift. The review's exact case - the first track selected, a 3-part file Piano, Bass, Drums - now has its own test, `app::app_tests::a_multi_part_import_after_the_first_track_keeps_the_order` (Session and Arrangement, with and without a saved default MIDI track): Piano, Bass, Drums after it, Piano selected, on the unchanged import code. Nothing changed in the import (no fix without a test that fails first); for the next review to close or to give a case that fails.

`src/editops.rs:945`: Each `insert_track` places its track after `sel.track()`, which is not moved between parts, so each part lands above the ones before; `first_new` then names the last part. Importing Drums, Bass, Lead with track 2 selected gives Lead, Bass, Drums with Lead selected.

**Fix:** Move the selection to each new track after inserting it (as `separate_stems` does), or insert at an index that goes up by one. Test: a 3-part import with track 2 selected gives Drums, Bass, Lead in order with Drums selected.

### - [ ] 981. Duplicate Loop changes how a clip envelope sounds when a bent segment runs past the loop end (#665 again: its fix covers the time edits) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)

`src/model.rs:2075`: Duplicate Loop cuts the envelope at `e` but leaves the last kept point's `curve`, and the copied points keep theirs; the bend now covers a shorter span, so the shape changes in both halves.

**Fix:** Set the kept point's curve to `l.piece_curve(p.beat, e)` before pushing the point at `e`, and the same for the last copied point; one helper shared with the time edits.
