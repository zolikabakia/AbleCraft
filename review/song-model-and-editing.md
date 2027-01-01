# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(206).md`](../ISSUES(206).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1603. Span's Legato cuts a sounding note short at a switched-off note (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. One rule for both Legatos, `transform::legato_ends`: the next start is that of a note that sounds.
- **To verify:** `app::limits_tests::legato_lasts_to_the_next_note_that_sounds` (the panel's button and Transform's Span)

`src/transform.rs:217`: `span` builds its list of next starts from every target note, switched-off ones included, though Glue, Ornament and Connect leave those out (#1113). Example: Notes at beats 0 and 2 with a deactivated note at beat 1, Span > Legato on all: the note at 0 ends at beat 1 and leaves a silent beat, instead of lasting to beat 2.

**Fix:** Take the starts only from notes that are not `off`; the clip panel's Legato button (src/clippanel.rs, about line 1020) builds its list the same way.

### - [x] 1606. Consolidating a time range that begins in the middle of a held MIDI note silences the rest of that note (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. `heard_part` marks a part that begins inside a clip (`ArrClip::chase`), and `arr_clip_notes` adds what is left of the notes held there (`ArrClip::held_notes`), in the pass of the loop playing there. Consolidate Time to New Scene goes the same way
- **To verify:** `app::cut_tests::a_note_held_across_a_cut_sounds_on`

`src/editops.rs:362`: `midi_range_clip` trims each clip with `heard_part`, and `arr_clip_notes` (line 113) then drops every note that started before the trimmed offset, although it was sounding there. `put_clip` also cuts the original at the range start, so nothing plays the remainder. Consolidate Time to New Scene uses the same function. Example: A pad clip at beats 0-8 has one note from 0 to 8. Select beats 4-8 and press Ctrl+J: before, the note sounds to beat 8. After, the left piece ends at 4 and the new 4-8 clip has no notes, so beats 4-8 are silent.

**Fix:** When `at` falls inside a clip (not at the clip's own start), also take the notes already sounding at `at`, in the pass of the loop playing there, as `Note::part` from beat 0 of the new clip.

### - [x] 1607. Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did' (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. The right piece of a split carries a mark (`ArrClip::chase`, saved only when set), and the engine starts the notes held across its start, as Chase MIDI Notes does. Every edit that cuts clips goes through `ArrClip::split`. A clip made shorter by its edge, and Sets saved before, play as they did. A piece pasted into a slot gets the rest of the held notes as notes of its own, unless it runs over its loop's end (there only the loop fits in a slot, as before)
- **To verify:** `app::cut_tests::a_note_held_across_a_cut_sounds_on` (Split, Split twice, Insert Silence, Consolidate, Consolidate Time to New Scene, pasted into a slot; played once, looped, a loop inside the clip; from the start, from the cut and after it), `app::cut_tests::a_clip_cut_short_by_its_edge_begins_as_it_did`

`src/model.rs:814`: The left piece ends the note at its edge. The right piece only has an offset past the note's start, and the engine's `emit_notes` never starts it, because `chase_notes` runs only when playback starts or jumps. It reaches every edit that uses `split_clips_at`, such as Split, Insert Silence, Paste Time and a clip dropped over another. Example: A clip at beats 0-8 holds one note from 0 to 8. Split it at beat 4 and play from 0: the note stops at beat 4. Start playback at beat 5 instead and Chase MIDI Notes makes the same note sound, so the clip plays differently depending on where playback starts.

**Fix:** Have the engine chase notes at the start of a clip whose `offset` is above 0, or have `split` give the right piece the remainder of notes held across the cut.

### - [x] 1608. Consolidating audio clips that have a Pan clip envelope pans the result twice when the track isn't centred (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. `engine::render_track` leaves a clip's Pan envelope out, and Consolidate and Freeze (Bounce Track in Place too) keep it on the new clip. Looked at its other callers: Bounce to New Track and Paste Bounced Audio had the pan baked in on a centred track; they carry it as an envelope now, none with Split Stereo Pan, which ignores it.
- **To verify:** `app::song_edit_tests::a_pan_envelope_is_not_heard_twice` (hard left and half left; Consolidate, Freeze, all the bounces)

`src/editops.rs:977`: While a clip plays, its Pan envelope replaces the track's pan. `render_audio_range` leaves that envelope in the render (`engine::render_track` strips only Send envelopes from clips) and does not carry it to the new clip, so the track's own pan or Pan lane is then applied on top of the baked-in pan. Freeze goes through the same `render_track`, and `freeze_track` also keeps only Send and panner envelopes. Example: A track is panned hard right and its audio clip has a Pan envelope at hard left, so the clip is heard on the left. After Consolidate the file holds sound only in its left channel and the clip has no Pan envelope. The track's hard-right pan then turns that channel down to nothing, and the part goes silent.

**Fix:** Strip Pan clip envelopes in `render_track`, and keep `AutoTarget::Pan` in the `heard_envelopes` filters here and in `freeze_track`.

### - [x] 1609. Slice to New MIDI Track gives slices of a Repitch-warped clip the wrong pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Each pad is tuned by `convert::Source::heard_shift`, the rule Convert to MIDI has (now in one place): with Repitch by the speed its part plays at - the tempo there, and the markers - else by Transpose and Detune.
- **To verify:** `app::song_edit_tests::slices_of_a_repitch_clip_are_at_the_pitch_heard`

`src/editops.rs:768`: It always tunes the pads by the clip's Transpose and Detune, but in Repitch mode the engine ignores both (`warped_sample` reads straight from the timeline) and the pitch comes from the Set's tempo against `warp_bpm`. Convert to MIDI already handles this case (#1351), but Slice does not. Example: A 120 BPM loop in Repitch mode plays in a 90 BPM Set, so it is heard about 5 semitones low. Slicing it gives pads that play at the file's original pitch and speed, with a gap after each slice. If Transpose is +12, the slices also play an octave up, which was never heard in the clip.

**Fix:** For a clip that is warped in a mode with no grain, set the pads' tune to `12 * log2(tempo / warp_bpm)`, using the tempo where the clip stands and allowing for warp markers, instead of Transpose and Detune.

### - [x] 1610. Convert to MIDI and Slice to New MIDI Track make a clip with the wrong loop length when the source loop is shorter than a sixteenth note (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. `model::played_region` stretches to the shortest a clip can be, 1/16 beat. Slice, Convert and Extract Groove use it.
- **To verify:** `app::song_edit_tests::a_very_short_loop_stays_as_long_as_it_is`

`src/model.rs:2116`: `played_region` stretches the region to at least 0.25 beats even when it is looped, so `to` lands past the loop's end and the made clip loops every 0.25 beats. The editor allows loops down to a 1/32 grid step (0.125 beats). An unlooped piece placed shorter than 0.25 beats also takes in audio past its end. Example: A warped audio clip stutters on a loop from beat 1.0 to 1.125. Slicing or converting it gives a MIDI clip that loops 1.0 to 1.25, so the stutter repeats at half the rate and plays 0.125 beats of audio that was never heard.

**Fix:** Use the 1/16-beat minimum that clips have (0.0625) instead of 0.25, or skip the stretch when `looped`.

### - [x] 1695. Legato on part of a melody runs the last selected note over the notes after it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. The same `legato_ends` takes the clip's notes, picked or not. That this wasn't meant: both buttons say a note lasts until the next one.
- **To verify:** `app::limits_tests::legato_lasts_to_the_next_note_that_sounds`

`src/transform.rs:222`: `span` looks for the next start only among the selected notes, so the last one goes on to the clip's end. Example: A 4-bar clip with a note on every beat, only the first selected, Span > Legato: that note becomes 16 beats long and sounds over every other note.

**Fix:** Look for the next start among all the clip's sounding notes; the clip panel's Legato button works the same way, so first check that this isn't intended.

### - [x] 1699. Strum leaves a hole where a chord has a switched-off note (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Strum takes only the notes that sound; so does Arpeggiate (`clippanel.rs`), which had the same hole at every step of a switched-off note. The other tools were looked at: Glue, Ornament and Connect leave them out already, the rest move or shape each note on its own.
- **To verify:** `app::limits_tests::switched_off_notes_take_no_place_in_a_strum`

`src/transform.rs:105`: `chord_groups` takes the switched-off notes in, so one of them uses up a place in the strum, though Glue, Ornament and Connect leave them out (#1113). Example: C, E and G on beat 1 with C deactivated, Strum up with Spread 100: E starts 0.1 beat late and G 0.2, so no note is left on the beat.

**Fix:** Strum only the notes that are not `off`.

### - [x] 1708. Glue throws away the expression of the notes it joins on (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. `Note::join`: the joined note has each note's curves where that note was, with a step between them where they differ. With more points than a note holds (8 a lane), the ones that change the curve least go (`Expr::draw`). A lane the later note has no points in goes on as the first one's, as before.
- **To verify:** `app::limits_tests::glue_keeps_the_expression_of_what_it_joins`, and the older `a_notes_curve_keeps_its_speed_when_its_length_changes`

`src/transform.rs:199`: `glue` only lengthens the first note and removes the others, so their bend, slide and pressure curves are lost without a word. Example: Two touching C3 notes, the second with a drawn pitch bend, are glued: the joined note plays the second half unbent.

**Fix:** Carry their points over into the joined note's curves, as far as there is room.

### - [x] 1710. Consolidating audio drops the clip's own time signature, while consolidating MIDI keeps it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. Consolidate takes the first clip's signature, Slice the source clip's; Convert to MIDI lost it too and keeps it now.
- **To verify:** `app::song_edit_tests::an_audio_clips_signature_is_kept`

`src/editops.rs:972`: `render_audio_range` builds the new clip with `Clip::midi` and copies only the name and colour of the first clip, whereas `midi_range_clip` also sets `clip.sig = first.clip.sig`. Slice to New MIDI Track (line 772) loses it the same way. Example: An audio clip with its Signature set to 3/4 in a 4/4 Set is consolidated. The new clip's Signature is back to the Set's 4/4, so its bar lines, its Position and Length readouts and a later '1 Bar' slice all count four beats to a bar.

**Fix:** Copy the first clip's `sig` in `render_audio_range`, and the source clip's `sig` in the slicer.

### - [x] 1711. After a take lane is deleted, the next one can get a name that another lane on the track already has (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 02:22 UTC. `Track::new_take_lane` counts on from the highest "Take N" on the track. It makes the lanes of recordings and of Insert Take Lane.
- **To verify:** `app::song_edit_tests::a_new_take_lane_has_a_name_of_its_own`

`src/model.rs:4618`: `new_take_lane` numbers the lane by how many lanes there are, and `delete_take_lane` leaves the other names as they were. It happens with recorded takes and with Insert Take Lane. Example: A track has Take 1 and Take 2. Delete Take 1 and record another pass: the new lane is also called Take 2, so the two takes can't be told apart by name when comping.

**Fix:** Number the new lane one above the highest 'Take N' on the track.
