# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1540. Span's Legato squashes notes to almost nothing in a clip that doesn't loop and whose End marker lies past the loop's end (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. Every tool goes by where the clip ends (`model::clip_end`): Span's Legato, the generators' length, Seed and Stacks
- **To verify:** `transform::tests::the_tools_go_to_where_the_clip_ends`

`src/transform.rs:218`: It takes `c.length`, the loop's length, as the clip's end, while such a clip plays on to its End marker (`model::clip_end`). The generators have the same mistake in `gen_end` (line 338) and stop writing at the loop's length. Example: A 4-beat clip with Loop off and End set to 8 beats, with one-beat notes at 0, 2, 5 and 7. Span > Legato gives the note at 7 a length of max(4 - 7, 0.03) = 0.03 beats instead of 1, so the last note, which was heard, becomes a tick. Rhythm, Euclidean, Seed, Shape and Stacks fill only the first 4 of the 8 beats that play.

**Fix:** Use `crate::model::clip_end(c)` in both, and in the note lengths that Seed and Stacks cut at `c.length`.

### - [x] 1543. A recording is thrown away when its track has a very long name (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. `safe_file_name` keeps at most 120 bytes, cut between letters: takes, freezes, stems, slices and exports all name their files with it
- **To verify:** `app::recording_tests::a_take_on_a_track_with_a_long_name_is_written`

`src/editops.rs:602`: `safe_file_name` keeps the whole name, and `take_to_clip` (src/app.rs:7887) adds ' Take', an id and a time to it, so the file name can pass the 255 characters (255 bytes on Linux) a file system allows. The write then fails and the take is dropped. Freeze, Bounce, Slice, Consolidate and Separate Stems use the same function and fail the same way. Example: Give an audio track a name of 240 letters (Rename has no limit, and names from files are kept up to 256), or on Linux one of 85 Japanese characters, which is 255 bytes. Record a take on it and press Stop. `write_render` fails because the name is too long, `take_to_clip` shows "Couldn't save the recording" and returns None, and `place_audio_takes` goes on to the next take. The recorded audio was held only in memory and is lost.

**Fix:** Cut the result in `safe_file_name` to a length that leaves room for what is added, counted in bytes and cut at a character boundary (120 bytes, say).

### - [x] 1544. Unfreezing a duplicated or pasted frozen track loses its Surround Panner and the panner's automation (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 09:25 UTC. `renew_copy_ids` gives a device found both in the live chain and in the kept original the same new id. Copies made before are paired in order at Unfreeze. Looked in Duplicate Track, copy and paste of tracks and groups, and Paste Time's new tracks, which all go through it
- **To verify:** `frozen_tests::a_copied_frozen_tracks_panner_stays` (Duplicate and paste, and a copy with the ids an older version gave)

`src/model.rs:3311`: `renew_copy_ids` gives the live panner one new id and the same panner in the kept original another, but `Track::unfreeze` matches the two by id (`live.iter().any(|l| l.uid == d.uid)`) and takes the panner as removed. This is not the older-Sets case left open in #1471. Example: In a 5.1 Set, freeze a track that has a Surround Panner placed at the rear, use Duplicate Track (or copy and paste a group holding it), then unfreeze the copy. The copy's live panner and its original's panner have different ids, so `self.devices.retain(...)` drops the panner. Its lane is dropped too, because `panners` is then empty. The copy plays from the front with no message.

**Fix:** Renew the ids once, use the same old-to-new map for the devices found in both the live chain and `frozen`, and add new ids only for those in the original alone.

### - [x] 1545. Paste Time can put a frozen track's rendered audio onto the unfrozen MIDI track, where it is silent (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 09:25 UTC. Copy Time notes the devices Flatten would remove; Paste Time takes the track as unfrozen when one of them is still there, whatever was added, moved or deleted since, and a MIDI original never gets the render's audio
- **To verify:** `frozen_tests::paste_time_knows_an_unfrozen_track_whose_devices_changed`

`src/model.rs:5034`: For a range copied while frozen, `paste_time` counts the track as unfrozen only if its top-level device ids are exactly those at copy time, so adding, deleting or moving one device after Unfreeze makes it look flattened. Example: Freeze a MIDI track, Copy Time over bars 1-4, unfreeze it, add an EQ, then Paste Time at bar 9. `back` is false, so `kept` becomes None. `of_its_kind` is true (MIDI is MIDI), so the last arm pastes the render's piece: an audio clip lands on the MIDI track instead of the notes, and the device automation is missing. On an audio track the render plays through the devices a second time.

**Fix:** When the original's kind differs from the render's (MIDI), decide by kind alone. For audio tracks, don't require an identical device list: treat the track as unfrozen if any of the original's devices that Flatten would have removed is still there.

### - [x] 1546. Two bars in a row get the same number when a time signature change comes less than half a bar after a bar line (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. A bar cut short by a signature change counts as a bar however short it is
- **To verify:** `bars_tests::bars_and_beats_turn_into_each_other`

`src/model.rs:2437`: `bar_at` rounds the bars before the change, so a cut-off bar shorter than half counts as none, and `bar_beat` then can't reach it. Insert, Delete and Paste Time can move a change to such a place. Example: A 4/4 Set changes to 3/4 at beat 16; Insert Silence of 1.5 beats earlier moves the change to 17.5. `bar_info(16.5)` gives bar index 4 from beat 16, and `bar_info(17.5)` gives index 4 again. `bar_beat(4.0)` returns 17.5, so beat 16.5 (`bar_of` = 4.125) turns back into 17.875. The control bar's position field, the count-in and an assistant's bar numbers all go to the wrong beat.

**Fix:** Count a cut-off bar as a bar (round up, with a small tolerance: `((c.beat - seg_start) / seg_len - 1e-6).ceil()`) and add a case under half a bar to `bars_and_beats_turn_into_each_other`, which tests only exactly half.

### - [x] 1547. Paste Time loses a Surround Panner's automation when the track was frozen or unfrozen between the copy and the paste (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 09:25 UTC. Paste Time keeps a Surround Panner's lanes with the mixer's, both ways round (frozen since the copy, unfrozen since the copy)
- **To verify:** `frozen_tests::paste_time_brings_the_panners_automation`

`src/model.rs:5048`: The panner stays live on a frozen track, but `lanes_of` sorts its lanes with the ordinary device lanes. The frozen track then gets only mixer lanes, and the unfrozen one (the `Some(k)` arm just above) gets the panner's lane from before the freeze. Example: In a 5.1 Set, copy bars 1-4 of a track with an automated Surround Panner, freeze the track, then Paste Time at bar 9. The live panner lane gets only the held gap, so the sound stands still over the pasted bars. The piece goes into the kept original, but Unfreeze keeps the live panner lane and drops the original's, so the movement never comes back. The other way round (copied frozen, pasted after Unfreeze), panner moves drawn while frozen are replaced by the old ones.

**Fix:** Let `lanes_of` treat lanes of a `surround_panner` as the mixer's, as `Track::unfreeze` does.

### - [x] 1548. Slicing a long looping clip can still leave the start of every loop pass silent (#1456 again, for clips with more slices than pads) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The slices that begin where the clip starts and where it loops are kept; the last of the others go to the one before them, and it is said how many
- **To verify:** `song_edit_tests::more_slices_than_pads_keep_the_loops_start`

`src/editops.rs:745`: The slice start put in for the loop start or the play start is sorted in with the rest, and `starts.truncate(room)` then cuts everything past the 92nd slice, that one included. Example: A looping 32-beat audio clip has its Start marker at 0 and its loop start at beat 24. Slice to New MIDI Track by 1/16 gives 128 starts, and only the first 92 (up to beat 22.75) are kept. The last slice's note starts at 22.75 and runs to the end, while the new clip loops from 24. From the second pass on no note starts inside the loop, so the clip is silent.

**Fix:** Keep the play and loop starts when trimming to `room` and drop other slice starts instead, and say in the message that the clip had more slices than pads.

### - [x] 1549. A Shift block of Session slots covers other slots after a scene is put in or taken out inside it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The block is remembered by its tracks' and scenes' ids: rows that move take it with them, and it is let go when a clip never picked would be in it
- **To verify:** `picks_tests::a_shift_block_stays_on_its_slots`

`src/selkeep.rs:269`: `keep_all` lets the block's far corner (`slot_anchor`) go only when the selected clip itself moved. When the selected clip is the block's upper end, a scene edit below it moves nothing there, and the corner keeps its old row number. Example: Click the clip in row 4, then Shift+click row 1, so rows 1 to 4 are picked with row 1 as the selected slot. Use Insert Scene: the new row goes in as row 2, the clip from row 4 is now in row 5, and the block still says rows 1 to 4. Delete then takes the clips of old rows 1 to 3 and leaves the fourth picked clip. If a scene inside the block is removed by a change that leaves the selection alone (an assistant's), the row below the block moves into it, and Delete takes a clip that was never picked.

**Fix:** Remember the corner by its track's and scene's ids in `Memo`, as the selected slot is, and find it again after an edit (or let the block go when it moved).

### - [x] 1550. In a Set that begins with a short time signature, a beat-sized grid snaps only to whole bars after a change to a longer one (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The grid remembers that a note value was picked, not bars, and its lines are then counted from each bar line; the menu ticks the one picked. Also the arrow keys, record quantize and a script's own grid
- **To verify:** `bars_tests::a_half_note_grid_is_not_a_bar`

`src/model.rs:2463`: `GridLines::around` compares the grid with the Set's first bar (`self.bar`), not with the bar at `beat`, so a grid as long as the first bar counts as 'every bar' everywhere. Example: The Set starts in 2/4 and changes to 4/4 at beat 8, with the Arrangement's fixed grid at 1/2 (2 beats). In the 4/4 part `around` takes the whole-bar branch with n = 1, so the lines are 8, 12, 16. A clip dragged to beat 10, the middle of the bar and on the 1/2 grid, jumps to 8 or 12.

**Fix:** Compare the grid with the length of the bar at `beat` (`len`), or have `grid_lines` told whether the grid is in bars or in beats.
