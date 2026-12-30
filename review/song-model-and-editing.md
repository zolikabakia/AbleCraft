# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1252. The Quantize note tool squashes short notes to almost nothing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. With "starts" only, the Quantize tool moves a note's start and leaves its length alone, as Quantize (Ctrl+U) does.
- **To verify:** `transform::...::chop_quantize_and_glue` (a short note moved past its old end; starts and ends too).

`src/transform.rs:165`: With Move on Starts (the default) it keeps each note's old end, so a note moved later loses that much length, down to 1/64 beat, and a note moved earlier grows. The app's own Quantize command (`quantize_selected`, src/app.rs:6280) moves only the start and keeps the length. Example: A note at beat 0.15 with length 0.1, Quantize to 1/16 at 100 %. It moves to 0.25, where its old end was, and is left 1/64 beat long: about 8 ms at 120 BPM, a click on a synth or pad. A played hi-hat or bass line comes out with random note lengths.

**Fix:** Leave `n.len` alone when only starts move, and change the `chop_quantize_and_glue` test, which expects the end to stay.

### - [x] 1254. A Set file with a huge launch quantization freezes the audio engine and then the window as soon as a clip or scene is launched (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. `sanitize` holds `Song::quant` and every clip's `launch_quant` (slots, Arrangement, take lanes, a frozen track's original) to 0..`MAX_QUANT` (32 beats: 8 Bars, the longest choice).
- **To verify:** `app_tests::a_huge_launch_quantization_is_held_as_the_set_opens` writes a Set file and opens it.

`src/model.rs:3587`: `sanitize` never holds `Song::quant` or a clip's `launch_quant`, and `next_bars_at` (src/engine.rs:2792) steps through `quant / 4` bars one by one while the engine is locked. Example: Open a .ablecraft file with "quant": 4e12 (or a clip with "launch_quant": 4e12), press Play, let the first bar pass and launch a clip. `quantized` computes bars = 1e12 and `next_bars_at` loops up to 1e12 times calling `bar_info`, so sound stops and the app hangs. This breaks the project's own review rule that a file must never hang AbleCraft.

**Fix:** Hold both in `sanitize` to the choices the menus offer (finite, 0 to 32 beats, in slots, the Arrangement, take lanes and frozen originals).

### - [x] 1255. Changing the Seg (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:38 UTC. `set_warp_bpm` says by how much it stretched the clip, and the clip panel moves an Arrangement clip's `offset` by as much (`stretch_place`) - for Seg. BPM's drag, double-click, :2 and *2, and for a MIDI clip's Stretch x2 and /2.
- **To verify:** `clippanel::stretch_tests::a_split_piece_plays_the_same_part_after_a_stretch` presses each of them in the panel.

`src/model.rs:2203`: BPM (or :2 / *2) of a split or trimmed Arrangement audio clip makes it play a different part of the recording. `set_warp_bpm` and `scale_clip_time` stretch everything on the clip's own timeline, but the `ArrClip::offset` that says where the piece starts is in the same beats and nothing scales it. Stretch x2 or /2 on a split MIDI clip (src/clippanel.rs:919) has the same fault. Example: A warped 16-beat loop at 120 BPM is split at beat 8, so the right piece has offset 8 and starts 4.0 s into the audio. Pressing :2 makes warp_bpm 60 and the clip 8 beats long, but the offset stays 8. The piece now starts 8.0 s in (or wraps round to the loop start) instead of 4.0 s, although the hint says 'The clip stays the same stretch of audio'.

**Fix:** When the edited clip is an Arrangement clip, multiply its `offset` by the same factor.

### - [x] 1256. Consolidating clips whose envelopes have bent (Alt+dragged) segments straightens the bends, so the sound changes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:30 UTC. `heard_envelopes` remembers which lane and part each point was read from and gives every piece the bend of the segment it is cut from (`piece_curve`), never across a loop wrap or from one clip into the next.
- **To verify:** `editops::tests::consolidated_envelopes_keep_their_bends` (whole, cut, looping, unlinked, the track's lane, a Send envelope of an audio clip).

`src/editops.rs:273`: `heard_envelopes` writes every point with `curve: 0.0`, both for the clips' own envelopes (`put`) and for the track lane it copies in (`put_track`, line 240). It samples values only at existing points, part edges and loop wraps. Freeze and Bounce in Place use it for Send envelopes too. Example: A MIDI clip has a filter envelope from 0 at beat 0 to 1 at beat 4 with curve 1.0, so its value at beat 2 is about 0.03. After Consolidate the new clip's envelope is a straight line and its value at beat 2 is 0.5.

**Fix:** Give each new point the bend of the segment it starts, using `piece_curve` / `rebend` as the time edits and Duplicate Loop do (#665, #981).

### - [x] 1257. Consolidating a time range that holds only deactivated audio clips replaces them with a new, active, silent audio file (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:30 UTC. `Track::heard_audio` gives only clips that are switched on; Consolidate, Consolidate Time to New Scene and `render_audio_range` (its name and warp too) all use it.
- **To verify:** `editops::tests::consolidating_a_deactivated_audio_clip_leaves_it`.

`src/editops.rs:938`: `has_audio` doesn't check `clip.active`, while the MIDI path skips deactivated clips. Consolidate Time to New Scene has the same test at line 603 and adds a scene with a silent clip instead of saying nothing plays there. Example: Deactivate an audio clip (key 0), leave it selected and press Ctrl+J. The render is silence, `put_clip` removes the deactivated clip and puts an active silent 'Consolidated' clip in its place, so the original can no longer be switched back on except through Undo.

**Fix:** Require `c.clip.active` in both tests, and in the `first` and warp checks of `render_audio_range`.

### - [x] 1258. Continue Playback (Shift+Space) starts from the insert marker, exactly like Play, instead of carrying on from where playback stopped (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. Where playback stopped is kept, and Continue Playback starts from it; once the insert marker is moved or set, Stop pressed again or another Set opened, it starts from the marker.
- **To verify:** `actions::continue_tests::continue_playback_goes_on_from_the_stop`

`src/actions.rs:92`: `continue_play` reads `rv.beat`, but `App::stop` (src/app.rs:2275) has already set the engine's beat back to `start_marker`, and the next frame copies that into `rv.beat`. Example: Put the insert marker at bar 1, press Space, let it play to bar 9 and press Space to stop. Shift+Space should go on from bar 9, but it plays from bar 1 again. The existing test only checks that the marker is kept, so it passes.

**Fix:** Remember the beat where playback stopped in `stop` and `stop_pressed`, start from it in `continue_play`, and drop it when the position is set by hand.

### - [x] 1259. When Consolidate fails to render or write the audio, the person is told 'No clips there to consolidate' instead of the real error (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:30 UTC. The errors are collected and `with_errors` puts them in the closing message: in its place when nothing came of the command, after it when only some tracks failed. The same in Consolidate Time to New Scene.
- **To verify:** `editops::tests::a_consolidate_that_fails_says_why` (one and two tracks, both commands).

`src/editops.rs:958`: `notify` keeps only the last message, so the message sent for the error is replaced before it is drawn. The same happens in Consolidate Time to New Scene ('Nothing plays in that time', line 622), and a partial failure is hidden by the success message in both. Example: The disk is full or the Samples folder is read-only. Consolidating an audio clip makes `render_audio_range` return 'Couldn't write the consolidated audio: ...', then `done == 0` overwrites it with 'No clips there to consolidate' although a clip is selected. With two tracks and one failure the message is just 'Consolidated 1 track'.

**Fix:** Collect the errors and show them in the final message.

### - [x] 1260. Dragging a warp marker that sits between two close neighbours can put it past the next marker, so the audio jumps backwards there (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. A marker is moved only when there is room between its neighbours, and the first one can go to beat 0.
- **To verify:** `detail::editor_use_tests::a_dragged_warp_marker_never_passes_its_neighbours` (the marker dragged in the waveform).

`src/model.rs:2174`: In `move_warp_marker` the lower limit wins when the neighbours are less than 1/32 beat apart (`hi.max(lo)`), and that can lie beyond the next marker. A first marker at beat 0 is also forced to 1/64 by any drag and can't be dragged back to 0. Example: Markers at beats 1.0, 1.005 and 1.01 (Shift places them off the grid, and Audio Quantize can pin hits this close). Dragging the middle one gives lo = 1.0156 and hi = 0.994, so it lands on 1.0156, after the third marker. `sanitize` then sorts the markers by beat, their seconds are out of order, and the audio plays backwards between them.

**Fix:** Leave the marker where it is when there is no room, and let the first marker reach 0.

### - [x] 1261. Turning the audio engine off while recording leaves the recording half open, so the next recording goes into the old take (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:01 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Switching the audio engine off now ends the recording like Stop does: the running take is placed and the transport stops (`finish_recording`, then `stop`, in `toggle_audio_engine`).
- **To verify:** `recording_tests::the_audio_engine_off_ends_the_recording`

`src/actions.rs:252`: `toggle_audio_engine` calls `rt.stop()` directly, while `App::stop` and `stop_pressed` also clear `take_pass` and `rec_notes`. Example: A MIDI track shows its take lanes and is recording. Turn Audio Engine off and on again from Options, then record another pass. `take_pass` still names the first pass's lane (src/app.rs:4454), so the new notes are mixed into that take instead of getting a lane of their own. A key held when the engine went off also stays in `rec_notes` and can be written with a wrong length by a release in the next recording.

**Fix:** Clear both here too, or stop through `App::stop`.
