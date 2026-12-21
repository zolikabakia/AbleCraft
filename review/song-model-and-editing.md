# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(74).md`](../ISSUES(74).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 747. An instrument swapped in by put_device leaves the old one's automation, envelopes and modulator targets behind (#721's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:42 UTC, on top of commit 6e7aa160. Track::put_device, replacing an instrument (and the engine's instruments in also), first collects the removed devices' ids at any depth and calls forget_devices: their automation lanes and clip envelopes go and no modulator keeps them as a target, as #721 does for the device view
- **To verify:** model::forget_tests::a_replaced_instrument_takes_its_lanes_along (fails without the call: the old instrument's lane stays)

`src/model.rs:2336`: When `put_device` replaces an instrument, the removed one's automation lanes, clip envelopes and modulator targets stay, pointing at a device that no longer exists, and are saved with the Set. Example: a Subtractive Synth with a cutoff lane; drop another instrument on the track from the browser (app.rs:4794) or let an assistant add one (mcp.rs:335/356): the `AutoTarget::Device{dev: old_uid}` lane and any LFO aimed at it stay, and drive the wrong device if the id is handed out again.

**Fix:** Before the `retain`, collect `device_uids_deep` of the removed instruments (and of `also`) and call `forget_devices(self, &gone)`, as app.rs:3297-3300 does for #721; a test.

### - [x] 748. Ungroup on a rack leaves the automation, envelopes and modulators aimed at the rack itself (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:42 UTC, on top of commit 6e7aa160, with #747. Track::ungroup_rack calls forget_devices for the rack's own id: its macros' lanes and envelopes and modulators aimed at it go; the chains' devices keep their ids and what aims at them
- **To verify:** model::forget_tests::an_ungrouped_rack_takes_its_own_lanes_along (fails without the call: the rack's lane stays)

`src/model.rs:2298`: `ungroup_rack` removes the rack device but not what targets the rack's own id: automation lanes on its macros, clip envelopes, modulators. Example: Macro 1 automated and an LFO targeting the rack; Ungroup (detail.rs:247): the lane and the LFO target stay, aimed at nothing, and are saved.

**Fix:** After `self.devices.remove(di)`, call `forget_devices(self, &[rk.uid])` (the chains' devices keep their ids); a test.

### - [x] 749. Copy, Paste and Duplicate Time leave a frozen track's kept original out of step (#520 covers only Delete and Insert Time) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:48 UTC, on top of commit edc5913e. Copy Time keeps each frozen track's kept original's part of the range in the chunk (TimeChunk::frozen, by its track's id), and Paste Time (so Duplicate and Cut/Paste Time) pastes it into the kept original, into the gap insert_time opened there; the per-track copy and paste are shared helpers (piece_of, paste_piece)
- **To verify:** model::frozen_time_tests::duplicate_time_reaches_a_frozen_tracks_original (fails without pasting into the kept original: Unfreeze would bring back a gap)

`src/model.rs:3802`: `copy_time` copies only `t.arrangement` and `paste_time` pastes only into it; the frozen original just gets the empty gap from `insert_time_in`. Example: Duplicate Time over bars 1-4 on a frozen track: the frozen audio is duplicated, the kept original gets a silent 4-bar gap, and Unfreeze brings back silence where the copy should be.

**Fix:** Carry the frozen original's clips and lanes in the chunk and paste them into `t.frozen`, as delete_time_in and insert_time_in recurse into it; a test.

### - [x] 750. Consolidating a split piece of a long looping clip drops notes: unheard passes before the offset use up the note limit (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:52 UTC, on top of commit f858b7d9. arr_clip_notes and arr_point_times start each looping note's (and envelope point's) passes at the first one at or just before the piece's offset (first_heard_pass, jumping whole loop spans), so the note limit counts only passes the piece can play
- **To verify:** editops::consolidate_tests::a_late_piece_of_a_long_loop_keeps_its_notes (a 64-note 1-beat loop over 2,000 beats cut at 1,990: 500 notes instead of 640 with the old walk from the clip's start)

`src/editops.rs:64`: `arr_clip_notes` shares one `passes` limit (MAX_GEN_NOTES) across all notes, and passes before the clip's `offset` (never heard) count too. Example: a 1-beat looping clip with 64 notes over 2000 beats, split near the end (offset about 1990): each note walks about 1990 unheard passes, the 100,000 limit runs out after about 50 notes, and Consolidate silently drops the rest's repeats. `arr_point_times` (line 106) has the same walk.

**Fix:** Start each note's loop at the first pass at or after `a.offset` (jump ahead by whole spans) and count only placed passes; the same in arr_point_times; a test.

### - [ ] 751. Duplicate Loop on a clip that doesn't loop, with its End marker before its length, plays the never-heard part between the halves (#663's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#663's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/model.rs:2042`: The span copied is the whole length and the End marker moves by it, so the part between the old End and the length now plays between the two halves (the End-marker move came with #663's fix, commit `dcece105`). Example: a non-looping 8-beat clip with End at 4; after Duplicate Loop, length 16 and End 12: playback runs 0-4, the never-heard 4-8, then the copy of 0-4, instead of 0-4 twice.

**Fix:** For a clip that doesn't loop, use start to End as the span: copy only the notes inside it, place them right after the End marker, and move the End marker by that span; a test.

### - [ ] 752. Consolidating warped audio under a tempo lane can freeze the window: each warp pin measures from the range start (#718's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#718's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/editops.rs:793`: Each pin calls `secs_between(&self.song, at, at + b)` from the range start (added with #718's fix, commit `bbbea975`), which steps 1/16 beat at a time and looks up the lane each step; with up to 4096 pins that is quadratic, on the UI thread. Example: a 2000-beat warped range under a tempo lane: about 2000 pins x up to 32,000 steps x a linear `tempo_at`: Ctrl+J hangs the window for seconds or more.

**Fix:** Build the pins in one running pass (add seconds from the previous pin to the next) or measure only between neighbouring pins; a test that counts the lane lookups.

### - [x] 753. Selecting another track without an edit keeps the old device number, which then names a device on the new track (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 01:06 UTC, on top of commit 8eccba54. Selection::keep drops the device number whenever another track was picked this frame without a device of its own, edit or not (the selected track's id compared with the one remembered), so it no longer names a device on the new track the person never picked
- **To verify:** selkeep::tests::another_track_picked_lets_the_device_go (fails without the check: device 0 stays picked on track 2)

`src/selkeep.rs:136`: The rule that drops a device number from another track's chain runs only when `edit_gen` changed. Example: device 2 (a reverb) picked on track 1; click a clip slot on track 3 (session.rs:1072 calls set_track only): `sel.device()` stays Some(2) and now picks track 3's third device; Rename (Ctrl+R) or the Device View act on a device the person never picked.

**Fix:** Run the device check whenever `chosen.track` is set and `chosen.device` isn't (compare the selected track's uid with `m.track_uid` even without an edit); a test.

### - [x] 754. Separate Stems switches the original clip off even when some stems failed, so their part of the sound is lost (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 01:02 UTC, on top of commit 062ef920. Separate Stems switches the original clip off only when every stem was written; when one can't be, the stem tracks made are taken back, the original plays on, and the message names the stem that failed. Slice to New MIDI Track says how many slices couldn't be written (they stay silent) instead of leaving them out without a word
- **To verify:** app::app_tests::a_failed_stem_leaves_the_original_playing (a folder in the Drums stem's place: fails without the fix, the original switched off with three stems)

`src/editops.rs:646`: Each failed stem is skipped with `continue`, and the original is switched off whenever at least one stem was made (`made == 0` is the only check). Example: the disk fills while the drums stem is written: vocals, bass and other go on new tracks, the original is switched off and the message says 'Separated into 3 stems': no drums until the person notices. Slice to New MIDI Track (lines 539-542) also skips failed slices without a word.

**Fix:** Switch the original off only when every stem was made; otherwise leave it on (or remove the stem tracks made) and name the stems that failed; the same note for failed slices; a test.

### - [x] 755. Save as Default Set doesn't count its file as written, so a render only the Default Set uses is deleted on exit (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:57 UTC, on top of commit 335b9296. Save as Default Set writes through App::write_set, which counts the file as written (sets_written), so sweep_renders on exit keeps a render only the Default Set uses
- **To verify:** app::app_tests::a_render_the_default_set_uses_is_kept (fails with the old plain write: the render is deleted)

`src/actions.rs:306`: Save as Default Set writes with `files::write_atomic` instead of `write_set`, so the file never goes into `sets_written`, and `sweep_renders` (on exit, #475) keeps only renders the Set, the undo steps or a file in `sets_written` use. Example: bounce a clip, Save as Default Set, start a new Set, quit: the render is deleted and the next New Set opens with that clip's audio missing.

**Fix:** After a successful write push `p` into `self.sets_written`, or write through `write_set`; a test.
