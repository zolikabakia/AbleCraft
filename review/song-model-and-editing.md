# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1021. Paste Time puts a track's unfrozen clips into its frozen render, or its render into the unfrozen track, when the track was frozen or unfrozen between Copy and Paste Time (came with #1003) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 06:24 UTC. paste_time matches each track's pieces to its state at paste time: frozen now, its kept original gets the original's piece (chunk.frozen) or, if it was copied unfrozen, the track's piece, and the render lane gets its own piece only when it was copied frozen (else only that piece's automation, no clips); not frozen, it gets the original's piece when there is one, else its own. Why #1003 exposed it: before, keep_frozen_clips put the frozen track back whenever its original didn't change (often, with nothing after the paste point), which hid the wrong paste; #1003's time_edit_settle lets time edits through, so it showed
- **To verify:** model::time_tests::paste_time_matches_each_track_as_it_is_now (copied unfrozen then frozen: no MIDI clip on the render lane, the kept original holds it; copied frozen then unfrozen: no audio clip on the MIDI track, the original's MIDI clip pasted); with the old loops it fails ('no MIDI clip on the render lane') - tried 2026-12-24; full suite 1138

`src/model.rs:4198`: `copy_time` stores each track's lane piece in `chunk.tracks` and a `chunk.frozen` piece only for tracks frozen at copy time; `paste_time` pastes `chunk.tracks` into the live lane and `chunk.frozen` into a kept original only if both still exist. Copy beats 0-4 of an unfrozen MIDI track, freeze it, Paste Time: the MIDI clips land on the frozen (Audio) lane and the kept original gets only the gap, so Unfreeze brings back silence there. Since #1003 `time_edit_settle` lets this through `keep_frozen_clips`. The other way (copy frozen, unfreeze, paste) puts the render's audio clips on the MIDI track.

**Fix:** In `paste_time`, match pieces to the track's state at paste time: frozen now - paste its `chunk.frozen` piece (or its `chunk.tracks` piece if none) into `fz` and only the gap into the render; not frozen - prefer its `chunk.frozen` piece over the render piece. Tests: both directions as described (no MIDI clip on the render lane, the kept original holds it; no audio clip on the MIDI track).
