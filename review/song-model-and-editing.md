# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1445. The Quantize note tool can silence notes near the end of a clip (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:18 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:14 UTC. one helper, `model::PlaySpan`, keeps a note that was heard in what the clip plays: past the end it goes round to the loop's start (or, played once, just inside the end), before the loop to its first beat. Used by the Quantize tool, the Quantize command and Strum; Ornament leaves out a grace note that would never play. Looked at every tool that moves notes: Stretch and a drag by hand go where they are sent, Recombine, Time Warp and Glue stay inside, recording with quantization already went round
- **To verify:** `clippanel::edge_tests::quantize_and_strum_keep_every_note_playing` (by the panel's button and the command)

`src/transform.rs:164`: A note that rounds up to the clip's end gets a start equal to `c.length`, and the engine never plays a note that starts there (`nt.start >= l` in `emit_notes`). Strum (line 105) pushes chord notes past the end in the same way. Example: A looped 4-beat clip was recorded with the next downbeat played slightly early, at beat 3.95. Quantize to 1/16 at 100 % moves it to 4.0 and it is no longer heard. Likewise, a four-note chord at beat 3.75 strummed with Spread 250 has its second note at 4.0 and the rest later, so only one note sounds.

**Fix:** Wrap or clamp the new start so it stays inside the clip, and check the plain Quantize in `src/app.rs` (`quantize_selected`), which rounds the same way.

### - [x] 1454. A Groove Pool groove can silence a clip's last or first note on every loop pass (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:14 UTC. `groove_notes` takes the clip and keeps each note in what it plays with the same helper, so the clip as heard, Commit, Consolidate and exports all have it
- **To verify:** `clippanel::edge_tests::a_groove_keeps_every_note_playing` (rendered, and by the Commit button)

`src/model.rs:2736`: `grooved` stores the moved notes without regard to the clip's loop: a note pulled to or past the loop end, or before the loop start, is skipped by `emit_notes` (engine.rs:5576, `nt.start >= l || nt.start < from`), and `arr_clip_notes` drops it from Consolidate too. Example: A looping 4-beat clip has a note played slightly early for the next downbeat, at beat 3.9, and gets the built-in 'Straight 8ths' groove (Timing 100 %). `apply_groove` moves it to 4.0, the loop end, so it never sounds. Likewise, with a loop start at beat 4, a note at 4.0 that Random moves to 3.98 is missing from every pass.

**Fix:** Give `groove_notes` the clip's start, loop start and end, and wrap a note pushed past the loop end to the loop start, or hold it just inside; hold one pushed before the loop start at the loop start.

### - [x] 1455. Consolidate draws wrong clip envelopes for loops whose length isn't exact in binary, such as triplet lengths (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. each point of the new envelope is worked out from the beat it has in the envelope itself, where that is known: the loop's start at a wrap, 0 at the wrap of an envelope with its own length, a point's own beat at a point
- **To verify:** `app::song_edit_tests::consolidate_draws_a_triplet_loops_envelope` (Ctrl+J, both kinds of envelope)

`src/editops.rs:322`: After each wrap `put(t, None)` works its position out again through `clip_pos` or `beat_in_clip`, and rounding can land it just before the loop end, so the point gets the end value instead of the start value. The unlinked branch does the same at line 293. Example: A clip loops over 4/3 beats with a Pan envelope from 0 to 1, placed at beat 0 for 16 beats, then consolidated. Running the same arithmetic gives a local position of 1.333333 instead of 0 at the wraps at beats 8, 9.33 and 10.67, and at 21 of the first 40 wraps. There the new envelope starts at 1 and stays high instead of jumping back to 0.

**Fix:** Pass the known local beat at a wrap (the loop start, or 0 for an unlinked envelope) instead of recomputing it.

### - [x] 1456. Slice to New MIDI Track can leave silence at the start of play and on every loop pass (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. a slice begins where the clip starts to play and where it loops from, beside the grid's or the hits'
- **To verify:** `app::song_edit_tests::slices_begin_where_the_clip_starts_and_loops` (the notes, and the sound on their pads)

`src/editops.rs:719`: Slices start only on the grid or at hits counted from `region.from`, while the MIDI clip starts at `play_at` and loops from `loop_at`. When one of those falls inside a slice, that slice's note lies before it and is skipped. Example: A looping 8-beat audio clip in a Session slot has its loop start at beat 2 and is sliced by 1 Bar. The slices start at 0 and 4 and the MIDI clip loops from 2. The note at 0 is before the loop start, so beats 2 to 4 are silent on every pass after the first, although the original played there. The same happens with a start marker at beat 2.

**Fix:** Add `region.play_at` and `region.loop_at` to `starts` (sorted, without duplicates) before cutting.

### - [x] 1457. Paste Time puts MIDI clips on an audio track when the range was copied before the track was frozen and then flattened (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. Copy Time keeps every track's kind and devices; pasted onto a track that has become an audio track since, a MIDI track's piece gives the mixer's lanes alone - no clips, no takes, no lanes of devices it had
- **To verify:** `app::song_edit_tests::paste_time_on_a_track_flattened_since` (Freeze and Flatten, and Unfreeze beside it)

`src/model.rs:4783`: #1042 covers only a range copied while the track was frozen: here `kept` is None and `t.frozen` is None, so the last branch pastes the old piece as it is. The old take lanes come back too (line 4759). Example: Copy Time over a MIDI track with a synth, then Freeze and Flatten it, then Paste Time. The flattened track is now an audio track without the synth. It gets the MIDI clips, which make no sound, and automation lanes for the synth that is gone.

**Fix:** Keep each track's kind and device ids in the chunk for every track, and paste only the mixer lanes when they no longer match.

### - [x] 1458. Paste Time can automate the wrong return's send (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. Copy Time keeps the returns' ids, and Paste Time gives Send lanes and the clips' Send envelopes the numbers those returns have now; those of a return that is gone are left out
- **To verify:** `app::song_edit_tests::paste_time_finds_the_return_again`

`src/model.rs:4650`: A `TimeChunk` names Send lanes by return number, and `paste_piece` uses that number as it is, so deleting a return between Copy and Paste shifts it. Send envelopes inside the pasted clips have the same problem. Example: Copy Time over a track with an automated send to return A, delete return A, then Paste Time. Return B is now number 0, so A's automation is written to the track's send to B. Automation copied for B (number 1) is dropped, because that number no longer exists.

**Fix:** Store the returns' ids in the chunk and translate the Send numbers when pasting, dropping lanes whose return is gone.

### - [x] 1459. Paste Time makes automation lanes for devices that are no longer on the track (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. Paste Time leaves out lanes and envelopes (the clips' and the takes') of a device that is no longer on the track, at any depth
- **To verify:** `app::song_edit_tests::paste_time_brings_no_lane_of_a_device_that_is_gone` (deleted, and grouped into a rack)

`src/model.rs:4655`: `paste_piece` calls `ensure_auto` for every Device lane in the chunk without checking that the device exists, and `fix` never removes such a lane. Example: Copy Time over a track whose filter is automated, delete the filter, then Paste Time. The track gets a lane named only 'Device' that moves nothing, and it is saved with the Set. `forget_devices` exists to prevent such lanes: an id used again later would be moved by it.

**Fix:** Skip a Device target when `t.device_deep(dev)` is None, and drop those envelopes from the pasted clips.

### - [x] 1460. A damaged Set file can hold locators, time signature changes and automation points at any finite beat (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. locators, signature changes and automation points of a Set being opened are held to 0..MAX_BEATS. Looked at the other beats in a Set: clips, notes, the loop and envelopes were held already
- **To verify:** `app::song_edit_tests::a_damaged_sets_beats_stay_in_the_song` (Next Locator)

`src/model.rs:3829`: `sanitize` holds clips, notes and the loop to MAX_BEATS, but never checks locators; signature changes are only checked for finite and not negative, and automation points only for finite. The .als importer already limits locators to 1e6. Example: Open an .ablecraft file with a locator at beat 1e300 and press Next Locator. `jump_locator` puts the marker and the engine there, where adding a block's length no longer changes the beat, so the transport stands still. The bar number saturates at i64::MAX. With two signature changes that far out, `bars +=` in `bar_at` overflows, which panics in a dev build.

**Fix:** Hold all three to 0..MAX_BEATS here.

### - [x] 1461. Grouping tracks leaves the numbered names after it out of step, and a later insert can give two tracks the same name (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. one place, `Song::moving_tracks`, renames the tracks that carry their number, used wherever tracks are put in, taken out or moved (Insert, Group, Ungroup, into and out of a group, Move, Duplicate, Paste, Delete, a track from the browser); a new group is named for its place as every new track is
- **To verify:** `app::song_edit_tests::numbered_names_follow_every_move`

`src/model.rs:3433`: `add_track` moves names like '4 Audio' up one, but `group_tracks` puts in a track without doing so. `ungroup`, `set_group` and `insert_track_block` in this file also change positions without renumbering. Example: In a new Set, group tracks 1 and 2: the list is now 1 Group, 1 MIDI, 2 MIDI, 3 Audio, 4 Audio, while the activators show 1 to 5. Insert an audio track after 2 MIDI: it is named '4 Audio', and the old '4 Audio' keeps its name because its prefix no longer matches its place.

**Fix:** One helper that renames tracks still carrying their old number, called wherever positions change.

### - [x] 1462. Duplicate Loop can change how the clip sounds when a note is longer than what is left of the loop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. Duplicate Loop cuts a note held past the loop's end there, as every pass did
- **To verify:** `clippanel::edge_tests::duplicate_loop_leaves_the_sound_as_it_was` (the button; what is heard before and after)

`src/model.rs:2519`: The engine cuts such a note at the loop end, but the first copy keeps its full length and now rings into the second half. Example: A looping 4-beat clip has a note at 3.5 that is 2 beats long. It sounds for half a beat each pass. After Duplicate Loop the note at 3.5 plays its full 2 beats, over the notes at the start of the second half, while the copy at 7.5 is still cut.

**Fix:** Cut the first copy's notes at `e` with `cut_to(e - start)`. Check first that ringing on isn't wanted here.

### - [x] 1463. The Set written by `ablecraft --make-demo` opens without its drum loop unless AbleCraft is started from the same folder (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. `write_showcase` makes its folder's path whole first. `--make-demo3` has no samples, so nothing to find
- **To verify:** `app::song_edit_tests::the_written_showcase_finds_its_loop` (written from another folder, by the test program run again)

`src/demo.rs:460`: The folder is used as typed, and with no folder given it is the relative `demo`, so the clip's sample path is saved as `demo/Samples/...`. `reload_audio` opens that path as it stands, not from the Set's folder. Example: Run `ablecraft --make-demo` in a terminal, then double-click the written `AbleCraft Feature Showcase.ablecraft`. The program's current folder is now another one, `demo/Samples/Showcase Loop 120bpm.wav` isn't found, and the '5 Loop' track is silent with its sample missing.

**Fix:** Make `dir` absolute (`std::path::absolute`) before building the song.

### - [x] 1464. A damaged Set with more than 128 pads in a drum kit can crash AbleCraft from the Chain Mixer (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:35 UTC. `sanitize` cuts a kit's `pads` and `pad_mix` to 128
- **To verify:** `app::song_edit_tests::a_damaged_kits_chain_mixer_works` (Solo on every chain shown)

`src/model.rs:3767`: `sanitize` never limits the length of `pads`, and `chain_mixer` (line 128) lists every filled pad, whatever its number. `set_chain_mix` (session.rs:711) then indexes `pad_mix`, which it has made only 128 long. Example: Open an .ablecraft file whose drum kit has `pads_by_note` set, 200 entries in `pads` with a sample at entry 150, and an empty `pad_mix`. Unfold the track's Chain Mixer and move that chain's volume or press its Solo. `d.pad_mix[150]` is out of bounds and the program panics.

**Fix:** Cut `pads` and `pad_mix` to KIT_PADS for each device in `sanitize`.
