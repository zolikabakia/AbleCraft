# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(76).md`](../ISSUES(76).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 662. A copied track loses any modulator mapped to its own volume or pan (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:36 UTC, on top of commit dbb67e33. Song::renew_copy_ids takes the id of the track copied from and points modulators naming it (the track's own volume or pan) at the copy, in its frozen original too; every caller (Duplicate, Paste, template track, Duplicate Return, insert_track_block) passes it
- **To verify:** model::repair_tests::a_copied_track_modulates_its_own_mixer (fails without the fix: the copy's LFO still names the source track)

`src/model.rs:2645`: The engine treats a target whose id is the hosting track's uid as its mixer (engine.rs:2370). `insert_track_block` (and the template-track drop at app.rs:3345) gives the track a new uid before `renew_copy_ids`, and `renew_device_ids` remaps only device ids, so `mod_target`/`mod_more` still name the source track. Example: a track's LFO is mapped to its own Volume; duplicate the track and the copy's volume no longer pulses.

**Fix:** Add (old track uid, new track uid) to the retarget map (also for the frozen original) before calling `retarget`.

### - [x] 667. Consolidating MIDI clips with different grooves loses the swing (#154's fix covers only matching grooves) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 19:23 UTC, on top of commit 236dd6f0. Track::midi_range_clip (Consolidate, Consolidate Time to New Scene) takes the Set's Groove Pool and Amount; when the clips' grooves differ, each clip's notes come in as its groove plays them (groove_notes) before they are joined, as the new clip carries one groove at most
- **To verify:** editops::tests::consolidated_clips_keep_their_own_grooves (fails without the fix: the swung clip's off-beat sixteenth comes in at 0.25, not 0.33)

`src/editops.rs:138`: When the clips' pool grooves differ (or one has none), the new clip gets no groove and the notes are copied as written, not as grooved. Example: clip A uses 'Swing 16ths 66' and clip B none; after Consolidate, A's part plays straight.

**Fix:** When the grooves differ, write each clip's notes through `groove_notes` before joining them, or keep the groove of the clips that have one.
