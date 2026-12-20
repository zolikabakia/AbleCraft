# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 661. Consolidated audio gets the track's Track Delay twice (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:32 UTC, on top of commit 451398a4. engine::render_track (Consolidate and Freeze) sets every track's and return's Track Delay to 0 in its copy: the rendered audio goes back on a track that still delays it, and another track's early delay no longer holds the render back
- **To verify:** engine::routing_engine_tests::a_render_leaves_track_delay_to_the_track (fails without the fix: the sound starts 1923 samples late with 40 ms Track Delay)

`src/editops.rs:693`: `render_audio_range` clears the copy's devices and automation but keeps `delay_ms`, which the offline render applies; the new clip goes back on the same track, which still delays it. Example: Track Delay +40 ms, consolidate a clip: it now plays 80 ms late against the other tracks.

**Fix:** Set `o.delay_ms = 0.0` in the render copy (and in `render_track` for Freeze).

### - [x] 662. A copied track loses any modulator mapped to its own volume or pan (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:36 UTC, on top of commit dbb67e33. Song::renew_copy_ids takes the id of the track copied from and points modulators naming it (the track's own volume or pan) at the copy, in its frozen original too; every caller (Duplicate, Paste, template track, Duplicate Return, insert_track_block) passes it
- **To verify:** model::repair_tests::a_copied_track_modulates_its_own_mixer (fails without the fix: the copy's LFO still names the source track)

`src/model.rs:2645`: The engine treats a target whose id is the hosting track's uid as its mixer (engine.rs:2370). `insert_track_block` (and the template-track drop at app.rs:3345) gives the track a new uid before `renew_copy_ids`, and `renew_device_ids` remaps only device ids, so `mod_target`/`mod_more` still name the source track. Example: a track's LFO is mapped to its own Volume; duplicate the track and the copy's volume no longer pulses.

**Fix:** Add (old track uid, new track uid) to the retarget map (also for the frozen original) before calling `retarget`.

### - [x] 663. Duplicate Loop on a MIDI clip with Loop off and an End marker adds a half that never plays (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:40 UTC, on top of commit ffcc76b4. model::duplicate_loop moves the End marker on by the copied span when the clip doesn't loop, and repeats each linked clip envelope in the new half (the first pass's end kept, the loop's points copied, its end value at the new end)
- **To verify:** model::routing_tests::duplicate_loop_plays_the_new_half_with_its_envelope (fails without the fix: clip_end stays at 4 of 8)
- **Re-checked:** 2026-12-20 10:54 UTC, still present (`src/model.rs:1990`); it reaches further: Duplicate Loop also leaves the clip's linked envelopes behind, so in the new half they hold their last value instead of repeating (medium review of part 5, commit `156ab2cb`)

`src/model.rs:1990`: It doubles the length and copies the notes but leaves `end_marker`, so `clip_end` still stops the clip at the old end; clip envelopes are not copied into the new half either. Example: a 4-beat clip, Loop off, End 4: after Duplicate the length is 8, notes are at 4..8, and playback still stops at 4; a volume ramp is flat in the second half.

**Fix:** When `!c.looping && c.end_marker > 0`, move `end_marker` by `span`, and copy each linked envelope's points in [ls, l) shifted by `span`.

### - [x] 664. Ungroup of a rack can put a MIDI effect after the instrument, where it does nothing (#404's fix doesn't check the order) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:44 UTC, on top of commit dcece105. Track::ungroup_rack also checks the order the devices would land in (MIDI effects, then the instrument, then effects on sound) and refuses, the rack kept, when it would break it (judged only when the rest of the track keeps the order)
- **To verify:** app::app_tests::rack_edits_keep_the_chain_rules (fails without the fix: a rack of Synth then Arpeggiator is ungrouped with the arpeggiator after the synth)

`src/model.rs:2228`: The devices are inserted chain after chain at the rack's place; only the instrument count and track kind are checked, not the MIDI effects -> instrument -> audio effects order. Example: a rack with chain 1 = [Poly Synth] and chain 2 = [Arpeggiator] on a MIDI track; Ungroup gives [Poly Synth, Arpeggiator] and the arpeggiator no longer changes the notes.

**Fix:** After inserting, check the order (or place each device with `put_device`'s rules), and refuse with Err if it can't be kept.

### - [x] 665. Copy, Paste and Duplicate Time straighten bent automation (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:51 UTC, on top of commit 1f0b5732. copy_time and paste_time carry each point's curve; where an edit cuts a bent segment (copy_time's edges, insert_time_in's gap, delete_time_in's cut) each piece gets the bend of what was cut (AutoLane::piece_curve: exact for a whole segment, otherwise the closest bend matched at its middle, within about 3 percent of the piece's range)
- **To verify:** model::time_tests::time_edits_keep_bent_automation (fails without the fix: a pasted piece of a bent fade plays straight)
- **Re-checked:** 2026-12-20 10:54 UTC, still present (`src/model.rs:3687`, `:3812`) (medium review of part 5, commit `156ab2cb`)

`src/model.rs:3687`: `copy_time` rebuilds every point with `curve: 0.0`, `paste_time` does the same (line 3812), and `insert_time_in`/`delete_time_in` add hold points with curve 0, which re-bends the segment before the edit. Example: a volume fade bent with Alt-drag, then Duplicate Time over it: the copy plays a straight fade.

**Fix:** Carry each point's `curve` through `copy_time` and `paste_time`, and split a bent segment at an edge without changing its shape.

### - [x] 666. Consolidate drops every unlinked clip envelope (#154's fix covers only linked ones) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 16:55 UTC, on top of commit 066ebee7. Track::midi_range_clip takes unlinked clip envelopes too, read as the engine plays them (value_in_clip, on their own loop from when each clip started): their points and either side of each of their own wraps, where heard
- **To verify:** editops::tests::consolidated_unlinked_envelopes_keep_moving (fails without the fix: the unlinked Volume envelope is not in the new clip)

`src/editops.rs:148`: `midi_range_clip` collects only lanes with `unlinked <= 0.0`, so an unlinked Volume, Pan or device envelope heard while the clips played is gone from the new clip (Ctrl+J and Consolidate Time to New Scene). Example: a MIDI clip with an unlinked 1-bar filter-cutoff envelope is consolidated; the filter stops moving.

**Fix:** Render unlinked lanes too, sampling `value_in_clip` at the clip's elapsed time (t + at - c.start), or keep them as unlinked lanes on the new clip.

### - [x] 667. Consolidating MIDI clips with different grooves loses the swing (#154's fix covers only matching grooves) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-20 19:23 UTC, on top of commit 236dd6f0. Track::midi_range_clip (Consolidate, Consolidate Time to New Scene) takes the Set's Groove Pool and Amount; when the clips' grooves differ, each clip's notes come in as its groove plays them (groove_notes) before they are joined, as the new clip carries one groove at most
- **To verify:** editops::tests::consolidated_clips_keep_their_own_grooves (fails without the fix: the swung clip's off-beat sixteenth comes in at 0.25, not 0.33)

`src/editops.rs:138`: When the clips' pool grooves differ (or one has none), the new clip gets no groove and the notes are copied as written, not as grooved. Example: clip A uses 'Swing 16ths 66' and clip B none; after Consolidate, A's part plays straight.

**Fix:** When the grooves differ, write each clip's notes through `groove_notes` before joining them, or keep the groove of the clips that have one.

### - [x] 718. Consolidated audio drifts out of time when the tempo changes inside the range (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:54 UTC, commit `156ab2cb` (medium review of part 5, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 17:00 UTC, on top of commit 3b99cfad. render_audio_range: when the consolidated clip is warped and the tempo changes inside the range (any beat off the average tempo by more than 1 ms), each beat is pinned with a warp marker at the seconds the render put it (secs_between; one pin per beat, at most 4096)
- **To verify:** editops::tests::consolidated_audio_keeps_time_across_a_tempo_change (fails without the fix: beat 2 reads 1.5 s of audio, not 1)

`src/editops.rs:739`: `render_audio_range` bakes the tempo lane's changing tempo into the audio, then marks the clip warped at one average BPM (len*60/secs), and `audio_secs` maps beats to seconds in a straight line. Example: tempo 120 BPM over beats 0-4 and 60 BPM over 4-8; consolidating audio 0-8 renders 6 s, so warp_bpm = 80; played under the same lane the first half runs 1.5x and the second 0.75x, off its beats.

**Fix:** When the tempo lane isn't flat over the range, add warp markers from `secs_between` (for example one per beat), or leave the clip unwarped.

### - [x] 719. Copy and Duplicate Time start with the wrong value when an automation step sits at the range start (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:54 UTC, commit `156ab2cb` (medium review of part 5, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 16:51 UTC, on top of commit 1f0b5732, with #665. copy_time starts the chunk with AutoLane::value_after, the value after a step sitting on the range start, not the one before it
- **To verify:** model::time_tests::a_copy_starting_on_a_step_starts_after_it (fails without the fix: the copy starts at 0.2 where the original held 0.9)

`src/model.rs:3686`: `copy_time` takes the start value from `value_at(a)`, the value before the jump, and copies only points strictly after `a`, so the value after the jump is lost. Example: points (0,0.2),(4,0.2),(4,0.9),(8,0.9); Duplicate Time over 4..8 gives a ramp from 0.2 to 0.9 where the original held 0.9. Any `delete_time` leaves such a jump at the cut.

**Fix:** When points sit at beat `a`, use the last one's value (just after `a`) for the chunk's first point.
