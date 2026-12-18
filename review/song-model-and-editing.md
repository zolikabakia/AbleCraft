# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(98).md`](../ISSUES(98).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 660. Consolidating audio on a track inside a group gives a silent clip, and the sound is lost (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)
- **Fixed:** 2026-12-18 08:40 UTC, on top of commit `b7a26b2f`. `engine::render_track` clears the rendered track's `group` in its copy of the Set (as it already cleared `output`), so the track goes straight to Main and not into its muted group. Consolidate (`render_audio_range`), Freeze and a session clip's render (`render_session_clip`) all go through it.
- **To verify:** `engine::routing_engine_tests::a_track_in_a_group_renders_its_own_sound`: a synth track inside a group, rendered on its own, isn't silent. The builder saw it fail without the fix (peak 0).

`src/editops.rs:692`: `render_audio_range` keeps the track's `group` in the render copy, and `engine::render_track` mutes every other track, that group included, so the member's sound goes into the muted group and never reaches Main. Freeze also calls `render_track` (app.rs:4896). Example: group two audio tracks, select time over one member's clips and press Ctrl+J: the clips become a WAV of silence.

**Fix:** In the render copy set `o.group = None` (and clear `o.output`), or unmute the track's ancestor groups as `stem_song` does; check Freeze too.

### - [ ] 661. Consolidated audio gets the track's Track Delay twice (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/editops.rs:693`: `render_audio_range` clears the copy's devices and automation but keeps `delay_ms`, which the offline render applies; the new clip goes back on the same track, which still delays it. Example: Track Delay +40 ms, consolidate a clip: it now plays 80 ms late against the other tracks.

**Fix:** Set `o.delay_ms = 0.0` in the render copy (and in `render_track` for Freeze).

### - [ ] 662. A copied track loses any modulator mapped to its own volume or pan (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/model.rs:2645`: The engine treats a target whose id is the hosting track's uid as its mixer (engine.rs:2370). `insert_track_block` (and the template-track drop at app.rs:3345) gives the track a new uid before `renew_copy_ids`, and `renew_device_ids` remaps only device ids, so `mod_target`/`mod_more` still name the source track. Example: a track's LFO is mapped to its own Volume; duplicate the track and the copy's volume no longer pulses.

**Fix:** Add (old track uid, new track uid) to the retarget map (also for the frozen original) before calling `retarget`.

### - [ ] 663. Duplicate Loop on a MIDI clip with Loop off and an End marker adds a half that never plays (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/model.rs:1990`: It doubles the length and copies the notes but leaves `end_marker`, so `clip_end` still stops the clip at the old end; clip envelopes are not copied into the new half either. Example: a 4-beat clip, Loop off, End 4: after Duplicate the length is 8, notes are at 4..8, and playback still stops at 4; a volume ramp is flat in the second half.

**Fix:** When `!c.looping && c.end_marker > 0`, move `end_marker` by `span`, and copy each linked envelope's points in [ls, l) shifted by `span`.

### - [ ] 664. Ungroup of a rack can put a MIDI effect after the instrument, where it does nothing (#404's fix doesn't check the order) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/model.rs:2228`: The devices are inserted chain after chain at the rack's place; only the instrument count and track kind are checked, not the MIDI effects -> instrument -> audio effects order. Example: a rack with chain 1 = [Poly Synth] and chain 2 = [Arpeggiator] on a MIDI track; Ungroup gives [Poly Synth, Arpeggiator] and the arpeggiator no longer changes the notes.

**Fix:** After inserting, check the order (or place each device with `put_device`'s rules), and refuse with Err if it can't be kept.

### - [ ] 665. Copy, Paste and Duplicate Time straighten bent automation (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/model.rs:3687`: `copy_time` rebuilds every point with `curve: 0.0`, `paste_time` does the same (line 3812), and `insert_time_in`/`delete_time_in` add hold points with curve 0, which re-bends the segment before the edit. Example: a volume fade bent with Alt-drag, then Duplicate Time over it: the copy plays a straight fade.

**Fix:** Carry each point's `curve` through `copy_time` and `paste_time`, and split a bent segment at an edge without changing its shape.

### - [ ] 666. Consolidate drops every unlinked clip envelope (#154's fix covers only linked ones) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/editops.rs:148`: `midi_range_clip` collects only lanes with `unlinked <= 0.0`, so an unlinked Volume, Pan or device envelope heard while the clips played is gone from the new clip (Ctrl+J and Consolidate Time to New Scene). Example: a MIDI clip with an unlinked 1-bar filter-cutoff envelope is consolidated; the filter stops moving.

**Fix:** Render unlinked lanes too, sampling `value_in_clip` at the clip's elapsed time (t + at - c.start), or keep them as unlinked lanes on the new clip.

### - [ ] 667. Consolidating MIDI clips with different grooves loses the swing (#154's fix covers only matching grooves) (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 5, song model and editing)

`src/editops.rs:138`: When the clips' pool grooves differ (or one has none), the new clip gets no groove and the notes are copied as written, not as grooved. Example: clip A uses 'Swing 16ths 66' and clip B none; after Consolidate, A's part plays straight.

**Fix:** When the grooves differ, write each clip's notes through `groove_notes` before joining them, or keep the groove of the clips that have one.
