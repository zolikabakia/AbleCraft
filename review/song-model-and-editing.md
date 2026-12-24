# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 1021. Paste Time puts a track's unfrozen clips into its frozen render, or its render into the unfrozen track, when the track was frozen or unfrozen between Copy and Paste Time (came with #1003) (Medium)

- **Status:** Open
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)

`src/model.rs:4198`: `copy_time` stores each track's lane piece in `chunk.tracks` and a `chunk.frozen` piece only for tracks frozen at copy time; `paste_time` pastes `chunk.tracks` into the live lane and `chunk.frozen` into a kept original only if both still exist. Copy beats 0-4 of an unfrozen MIDI track, freeze it, Paste Time: the MIDI clips land on the frozen (Audio) lane and the kept original gets only the gap, so Unfreeze brings back silence there. Since #1003 `time_edit_settle` lets this through `keep_frozen_clips`. The other way (copy frozen, unfreeze, paste) puts the render's audio clips on the MIDI track.

**Fix:** In `paste_time`, match pieces to the track's state at paste time: frozen now - paste its `chunk.frozen` piece (or its `chunk.tracks` piece if none) into `fz` and only the gap into the render; not frozen - prefer its `chunk.frozen` piece over the render piece. Tests: both directions as described (no MIDI clip on the render lane, the kept original holds it; no audio clip on the MIDI track).
