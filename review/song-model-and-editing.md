# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(39).md`](../ISSUES(39).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1040. The Chop and Ornament transforms ignore MAX_GEN_NOTES, so repeating them on a big clip can grow it to hundreds of thousands of notes and freeze the window (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 09:21 UTC. chop() leaves a note whole (and stops) once cutting it would take the clip past MAX_GEN_NOTES - a whole note at a time, so no note is left half cut; ornament() stops adding grace notes at MAX_GEN_NOTES; both add '(stopped at 100000 notes in the clip)' to their status line, as Connect does
- **To verify:** transform::tests::chop_and_ornament_stop_at_the_limit (20,000 four-beat notes chopped at 16 parts: at most MAX_GEN_NOTES; Ornament on a full clip adds none); without chop's limit it fails at 320,000 notes, without ornament's at the grace-note check - tried 2026-12-24; full suite 1146

`src/transform.rs:107`: Every generator, Connect and Arpeggiate stop at MAX_GEN_NOTES (100,000); chop() adds up to Parts-1 (15) notes per target note and ornament() one per note, with no limit. A clip of 50,000 one-beat notes chopped at 16 parts becomes 800,000 notes, which the views and engine sync then walk on every edit.

**Fix:** Stop adding in chop() and ornament() once `c.notes.len() + added.len()` reaches MAX_GEN_NOTES and say so in the status line as connect() does. Test: 20,000 four-beat notes chopped at 16 parts end with at most MAX_GEN_NOTES (320,000 today).

### - [x] 1042. Paste Time of a range copied while a track was frozen, pasted after that track was Flattened, puts the pre-freeze MIDI clips and device lanes on the flattened audio track instead of its rendered audio (#1021 again, in part) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 09:14 UTC. copy_time also records, with each frozen track's kept piece, the kept original's kind and device ids (TimeChunk::frozen_from); paste_time takes the kept piece for an unfrozen track only when the track is that original again (same kind and device ids, as unfreeze_track restores them). A Flattened track keeps the render's kind and devices, so it gets the render's piece (audio clip, mixer lanes)
- **To verify:** app::app_tests::paste_time_after_flatten_keeps_the_render (frozen MIDI track with a synth and a device lane, copy_time, flatten_track, paste_time(4): the clip at 4 is the render's audio and no Device lane remains); with the check taken out it fails (the MIDI clip 'notes') - tried 2026-12-24; the Unfreeze paste tests still pass; full suite 1145

`src/model.rs:4251`: `paste_time` picks a track's piece by whether it is frozen at paste time: with `t.frozen` None and a kept-original piece in the chunk it assumes the track was Unfrozen and pastes the original's clips and Device lanes. Flatten (app.rs:5928, track menu session.rs:1765) also leaves `frozen` None but the track stays an Audio track with no devices playing the render. Freeze a MIDI track with a synth, Copy Time bars 1-2, Flatten, Paste Time at bar 3: bars 3-4 get the synth's MIDI clip on an audio track (silent) plus lanes for a device that no longer exists; the render for that range is lost. Dates from #749/#1021's kept-piece choice.

**Fix:** Take the kept piece only when the track was really unfrozen (store the kept original's kind or device uids with each `chunk.frozen` entry and match them), otherwise paste `piece` (the render's clips and mixer lanes). Test: MIDI track with subtractive_synth and a MIDI clip, frozen = clone, arrangement replaced by an audio render clip, copy_time(0,4), flatten_track, paste_time(4): the clip at beat 4 is the audio render and no Device lane remains (fails today).
