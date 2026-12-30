# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1113. Three note tools treat switched-off notes as if they were playing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:17 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The note tools leave switched-off notes out.
- **To verify:** `transform::tests::switched_off_notes_stay_out_of_the_note_tools`

`src/transform.rs:186`: Glue joins a sounding note onto a switched-off one of the same pitch, and the result is silent; Ornament (line 241) and Connect (line 349) add sounding notes next to switched-off ones, because they always write `off: false`. Example: Switch off a C3 with the 0 key, with a sounding C3 right after it, then run Glue on the clip: the sounding note is removed into the grey one and goes silent. Run Ornament instead, and the switched-off note gets a grace note that is heard.

**Fix:** Have the three tools skip notes with `off` set.

### - [x] 1122. Consolidate (and Consolidate Time to New Scene) replaces audio with a silent clip while any return track is soloed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `render_track` clears Solo on the returns and Cue mode in its copy.
- **To verify:** `engine::render_track_tests::a_track_render_leaves_the_mixer_out`, `editops::tests::consolidated_audio_keeps_its_device_and_send_envelopes`

`src/editops.rs:953`: `render_audio_range` hands the Set to `engine::render_track`, which clears Solo on the tracks but not on the returns, so `Song::solo_heard` reports every track's own output as off. Example: Solo return A, select an audio clip in the Arrangement and press Ctrl+J. `solo_heard` returns heard = [false; n] because `any_ret` is true and no track is soloed, so `mix_out` skips the track's output. The new WAV is silent and `put_clip` puts it in place of the original clip.

**Fix:** Clear `solo` on `s.returns` (and set `cue_mode` off) in the rendered copy, best in `render_track` so Freeze and Bounce are covered too.

### - [x] 1123. Consolidating audio clips loses their clip envelopes for device controls, and bakes return effects into the sample when they have a Send envelope (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Send envelopes are left out of the render (as #1049), and the consolidated clip carries the joined Send and device envelopes (`Track::heard_envelopes`, taken out of `midi_range_clip`).
- **To verify:** `editops::tests::consolidated_audio_keeps_its_device_and_send_envelopes`

`src/editops.rs:927`: `render_audio_range` clears the devices, so a Device envelope drives nothing in the render, and the new clip gets no envelopes. A Send envelope overrides the zeroed sends in `mix_out`, and the returns still play into the render. Example: An audio clip has an envelope sweeping the track's Auto Filter frequency and one on Send A. After Ctrl+J the filter no longer moves, and the reverb of return A is printed into the consolidated WAV. That dry-plus-wet audio then runs through the track's devices again.

**Fix:** Strip Send and Device envelopes from the clips in the rendered copy, and carry them over to the new clip as `midi_range_clip` does.

### - [x] 1124. A damaged or hostile Set file can still send infinite levels to the engine and the mix (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. `sanitize` holds every level a file gives (tracks, sends, chains, zones, devices) to finite values in range; #854 had covered only the clips' values.
- **To verify:** `model::cycle14_tests::no_infinite_level_comes_in_from_a_file`

`src/model.rs:3272`: `sanitize` checks clip gain, device settings and zones, but not a track's `volume_db`, `pan`, `sends` and `delay_ms`, nor chain and pad levels. `tidy_lanes` (line 3245) only checks that automation values are finite, not that they are within 0..1; note `vel` and `prob`, scene tempo, the loop and the tuning tables are unchecked too. Example: A .ablecraft file has `volume_db: 1e39` (which reads as an f32 infinity) or a Volume automation point with value 1000. The value 1000 becomes 75,930 dB, `db_to_gain` gives infinity, and the mix is infinite or NaN from the first block. This breaks the project rule that NaN and infinite values never reach the engine, and #854 covered only clip values.

**Fix:** Hold these to their ranges in `sanitize`, for frozen originals as well.

### - [x] 1125. A deactivated note still bends the notes that are playing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. A switched-off note's expression no longer reaches the notes that sound.
- **To verify:** `model::cycle14_tests::a_switched_off_note_bends_nothing`

`src/model.rs:320`: `expression_at` picks the latest-starting note with expression at the play position without skipping notes that are `off`; `expressions_at` (line 332) has the same gap. Example: A held C3 plays on a Poly Synth, and a later note over it has a +12 semitone pitch curve and is switched off with the 0 key. The switched-off note makes no sound, but the engine sends its pitch bend, slide and pressure to the whole instrument, so the C3 slides up an octave.

**Fix:** Add `!n.off` to both filters.

### - [x] 1126. A duplicated or pasted group with a frozen track in it keeps that track's sidechain on the original group's tracks (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. A copied track block re-keys the sidechains of what its frozen tracks keep for Unfreeze too; #464's fix renewed only the live devices.
- **To verify:** `model::cycle14_tests::a_copied_frozen_track_is_keyed_from_its_own_group`

`src/model.rs:2895`: `insert_track_block` remaps sidechain ids only in `t.devices`, not in the kept original `t.frozen`, although `renew_copy_ids` handles both for device ids. #464's fix does not reach this case. Example: A group holds Kick and a frozen Bass whose compressor is keyed from Kick. Duplicate the group and unfreeze the copied Bass: its compressor ducks to the original Kick, not the copy. Muting, editing or deleting the original then changes the copy's sound.

**Fix:** Also run `keys` on `t.frozen`'s devices.

### - [x] 1127. Soloing a MIDI track that plays another track's instrument gives silence (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Solo follows MIDI To and MIDI From as it does Audio To; #756 had covered only groups and Audio To.
- **To verify:** `model::cycle14_tests::a_soloed_midi_track_is_heard_through_the_instrument_it_plays`

`src/model.rs:2975`: `solo_heard` follows only `plan.audio_to` from the soloed track, so the track reached through MIDI To (or one taking MIDI From it) counts as not heard. Example: Track 1 has only a MIDI clip and its MIDI To is '2-Keys', where the synth is. Pressing Solo on track 1 marks only track 1 as heard. It makes no sound itself and track 2's output is off, so nothing plays. This is the same symptom #756 fixed for groups and Audio To.

**Fix:** Also mark the `midi_to` target, the tracks whose `midi_from` is the soloed track, and where their sound goes.

### - [x] 1128. After an end track of an Arrangement time selection is moved, the selection grows over tracks that were never selected (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. The time selection remembers every track in it by id and keeps the most of them still side by side; #925's fix remembered only its two ends.
- **To verify:** `selkeep::tests::a_time_selection_never_grows_over_other_tracks`

`src/selkeep.rs:179`: `keep_arr_sel` remembers only the first and last track by id and rebuilds the range between their new places. A track inserted between them is taken in the same way. Example: Select bars 1-4 on tracks 1 and 2, then drag track 1 to the end of an 8-track Set. The selection now runs from the new place of track 2 to that of track 1, which is all 8 tracks. Delete or Consolidate then hits clips on six tracks the person never picked, the harm #925 was meant to stop.

**Fix:** Remember the ids of every selected track, and drop or shrink the selection when the tracks at the new positions are not that set.

### - [x] 1129. Slice to New MIDI Track ignores the clip's Gain, Transpose and Detune, so the slices play at another level and pitch than the clip (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The audio commands work on the clip as it is heard (`editops::as_heard`): Quantize Audio and slicing follow its warp, start and gain.
- **To verify:** `editops::tests::slices_and_quantize_follow_what_the_clip_plays`

`src/editops.rs:656`: The slice loop copies raw samples from `data.ch()` and sets neither the gain on them nor the pads' tuning. Example: A loop clip has Gain -12 dB and Transpose +5. Slicing it gives a kit that plays 12 dB louder and five semitones lower than the clip it stands in for.

**Fix:** Multiply by the clip's gain when writing the slices, and set each pad's `pad_mix` tune from transpose and detune (or say that they are left out).

### - [x] 1130. Consolidating MIDI clips that share a groove can move the swing to the wrong steps (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Consolidate keeps one groove only where the pieces lie in step with it; else the notes are written as grooved.
- **To verify:** `editops::tests::a_consolidated_groove_keeps_its_steps`

`src/editops.rs:205`: `midi_range_clip` keeps the notes ungrooved and puts the groove on the new clip, but a groove's step is counted from the clip's own beat 0 (`library::apply_groove`). That beat 0 moves when the range does not start a whole groove length from the clip's start. Example: A clip at beat 0 uses Swing 16ths 66. Select from beat 0.25 to 4.25 and press Ctrl+J. The note at 0.25, an off-beat played late, becomes step 0 and plays straight, while every on-beat note becomes an odd step and plays late.

**Fix:** Keep the shared groove only when every clip's origin lines up with the new clip's by a multiple of the groove length; otherwise write the grooved notes in, as for differing grooves.

### - [x] 1131. Consolidate squeezes a note's expression curves when the note is cut at the loop's turn or the clip's end (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. A note cut short keeps its expression curves as far as it still sounds (`Note::cut_to`), not squeezed into its new length.
- **To verify:** `editops::tests::a_cut_notes_curve_isnt_squeezed`

`src/editops.rs:116`: `arr_clip_notes` shortens `m.len` but keeps the whole `expr`, whose points are fractions of the note's length. `midi_range_clip` does the same when it trims to the range. Example: A 4-beat note bends from 0 to +12 semitones over its length, in an Arrangement clip cut to 2 beats. Before Consolidate the bend has reached +6 at the cut; afterwards the 2-beat note carries the whole curve and bends to +12 at twice the speed.

**Fix:** When the length is cut, keep the left part from `n.expr.split(new_len / n.len)`, as splitting a note in the editor does.

### - [x] 1132. Ungrouping a rack that is switched off turns its effects on without a word (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Ungrouping a rack that is off leaves its devices off.
- **To verify:** `model::cycle14_tests::an_ungrouped_rack_that_was_off_stays_silent`

`src/model.rs:2460`: `ungroup_rack` moves the chains' devices onto the track with their own `on` state and never looks at `rk.on`, and the note about what was lost does not mention it. Example: An effect rack with a distortion and a delay is bypassed with its on/off button. Ungroup puts both devices on the track, switched on, and the track suddenly plays through them. With a single plain chain no message is shown.

**Fix:** When the rack is off, switch the devices taken out of it off too (or add it to the `lost` note).

### - [x] 1133. Slice to New MIDI Track cuts the wrong stretch of an unwarped Arrangement clip when the Set has a tempo lane (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Slices keep the clip's gain and tuning.
- **To verify:** `editops::tests::slices_and_quantize_follow_what_the_clip_plays`

`src/editops.rs:601`: It turns beats into audio frames with `self.song.tempo`, but the engine plays an unwarped clip by the tempo lane's tempo there. Audio Quantize (`quantize_audio`, line 438) gets the same fixed tempo and stores it as `warp_bpm`, so the clip changes speed. Example: The Set's tempo is 120 and its tempo lane holds 60 BPM. An unwarped 8-beat clip plays 8 seconds of audio, but Slice reads 8 beats at 120 and puts only the first 4 seconds on the pads, each at the wrong beat. Quantizing the same clip warps it at 120 BPM, so under the 60 BPM lane it then plays at half speed.

**Fix:** Use the tempo in force at the clip's place (`tempo_at` / `secs_between`) for unwarped Arrangement clips in both; `convert_to_midi` in src/convert.rs has the same line.

### - [x] 1134. Recording audio while a tempo lane plays trims and places the take wrongly (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. A take's beats come from the tempo lane as it was while recording (`Song::beat_after`), and its warp follows it.
- **To verify:** `app::app_tests::a_take_under_a_tempo_lane_is_placed_and_warped_by_it`, `model::time_tests::a_beat_is_found_back_from_its_seconds`

`src/model.rs:1997`: `trim_take` takes one fixed `fpb` (frames per beat), and `place_audio_takes` in src/app.rs works it out from `self.song.tempo`, not from the lane the engine follows. The recorded clip's length and `warp_bpm` come from that same tempo. Example: The Set's tempo is 120, a tempo lane holds 60 BPM, and Punch Out is at beat 8 for a take started at beat 0. The take holds 8 seconds up to there, but 8 beats at 120 BPM are 4 seconds, so the second half of the recorded part is cut off. What is left is warped at 120 BPM and plays back at half speed under the lane.

**Fix:** Turn frames into beats with the lane (as `secs_between` does) for the punch points and the clip's length, and pin the clip's warp to it as `warp_pins` does for Consolidate.

### - [x] 1135. A warped Multi Sampler zone can take its tempo from a folder's name instead of the sample's (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The zones give the file's name only (`Zone::name_bpm`), and `bpm_from_name` tries every 'bpm' in it until one has a valid number.
- **To verify:** `model::time_tests` (the test of `bpm_from_name`, extended)

`src/model.rs:2098`: `bpm_from_name` uses the first 'bpm' in the text it gets, and `Zone::warp_beats` (line 1445) and `slice_zone` in src/zoneview.rs hand it the whole path. A folder with 'bpm' but no number before it hides the file's own tempo altogether. Example: The sample is `D:\Loops 120bpm\drums 90bpm.wav`. Its zone's beats are worked out at 120 BPM, so a 4-beat loop counts as 5 beats, plays out of time with Warp on, and is sliced off the beat. With the folder `BPM Pack` no tempo is found for the file at all.

**Fix:** Pass only the file name's stem from those callers, and try every 'bpm' in it until one has a valid number.

### - [x] 1136. A Set slower than 60 or faster than 240 BPM changes speed as soon as it gets a tempo lane (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The tempo lane covers 20-999 BPM like the tempo box; a Set saved before has its lane's points converted as it opens (`Song::opened`), so it plays as it did.
- **To verify:** `model::cycle14_tests::a_tempo_lane_reaches_every_tempo_and_old_ones_stay` and the engine's tempo automation test

`src/model.rs:839`: `tempo_to_norm` clamps to 60-240, while a Set may run at 20-999 (`TEMPO`), and `ensure_auto` starts a new lane at the clamped tempo without a word. Tempo automation imported from a Live Set is clamped in the same way (src/als.rs). Example: A Set runs at 45 BPM. The person adds one Song Tempo point at bar 40 to speed up the ending. `ensure_auto` creates the lane with 60 BPM at beat 0, so the whole song before that point now plays a third faster.

**Fix:** Widen the lane's range (with saved lanes converted), or refuse or warn when the tempo lies outside it.

### - [x] 1137. With Tempo Follower on, the Set can stay at a wrong tempo although the beat is heard clearly (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. `feed` and `settle` compare the settled tempo with the tempo in force, so one changed elsewhere is put right.
- **To verify:** `follow::tests::a_steady_beat_puts_a_changed_tempo_right`

`src/follow.rs:184`: `settle` reports a tempo only when it differs from the last one it reported, not from the tempo the Set has now. A tempo typed by the person or set by a scene, or an estimate the engine dropped because a tempo lane was playing, is therefore never corrected while the beat stays steady. Example: A drum machine plays a steady 120 BPM into the input and the Set follows it. A scene with its own tempo of 100 is launched. The next estimates still settle on 120.00, which equals `self.tempo`, so `feed` returns None and the Set stays at 100, out of time with the drum machine.

**Fix:** Compare the settled tempo with the tempo in force (pass it to `feed`), or clear `self.tempo` whenever the tempo is changed elsewhere or an estimate is dropped.

### - [x] 1138. The Navigate menu's Previous and Next can select a track that isn't shown (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Next and Previous step through the tracks that show (`visible_tracks`).
- **To verify:** `app::picked_things_tests::next_and_previous_pick_only_tracks_that_show`

`src/actions.rs:212`: `select_neighbor_track` steps through every track index and doesn't skip the members of a folded group, unlike the Shift picks, which use `visible_tracks`. Example: A folded group holds tracks 3 to 6 and the group track is selected. Choosing Next selects hidden track 3, so no name plate shows as selected. Solo, Arm, Rename or a pasted device then works on a track the person can't see.

**Fix:** Step through `visible_tracks()` instead of all the indices.
