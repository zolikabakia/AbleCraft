# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1607. Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did' (High)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-01 (separate reviewer), partial:** Test `app::cut_tests::a_note_held_across_a_cut_sounds_on` fails with the chase at a piece's start out, but it cuts only at beat 10 at 120 BPM. At other ordinary places the held note is still silent after the cut: 3 of 63 quarter-beat cuts at 120 BPM (2.5, 2.75, 3.0), 4 at 100 and 4 to 6 at 128 BPM, and other ones once the song loops. Cause: in `play_part` (src/engine.rs:6044) `((s - e0) / bpf) as usize` rounds 31.9999 down to 31, so in `chase_notes` (the check `h.1 > from + bpf`, about src/engine.rs:7985) the left piece's note, ending at frame 32, counts as still sounding and the right piece's is left out. Fix: round the cut's frame as the note's end is (add 1e-6 before the cast), or let a note ending within two frames not hold the pitch; test every quarter beat at several tempos, and with the song looped over the cut.
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. The right piece of a split carries a mark (`ArrClip::chase`, saved only when set), and the engine starts the notes held across its start, as Chase MIDI Notes does. Every edit that cuts clips goes through `ArrClip::split`. A clip made shorter by its edge, and Sets saved before, play as they did. A piece pasted into a slot gets the rest of the held notes as notes of its own, unless it runs over its loop's end (there only the loop fits in a slot, as before)
- **Fixed again:** 2027-01-01 08:14 UTC. The frame of the cut is rounded as the note's end is, and a note ending within two frames of the cut no longer holds its pitch: the right piece goes on with it at every quarter beat, tempo and round of the loop. Looked at the other place that chases notes (the playhead moved or started): it begins on a block's first frame, where the two can't differ
- **To verify:** `app::cut_tests::a_note_held_across_a_cut_sounds_on` (Split, Split twice, Insert Silence, Consolidate, Consolidate Time to New Scene, pasted into a slot; played once, looped, a loop inside the clip; from the start, from the cut and after it), `app::cut_tests::a_clip_cut_short_by_its_edge_begins_as_it_did`; for the last fix: `app::cut_tests::a_held_note_sounds_on_at_every_cut` (31 cuts at 100, 120, 128 and 173.3 BPM, once and with the song looped over the cut)

`src/model.rs:814`: The left piece ends the note at its edge. The right piece only has an offset past the note's start, and the engine's `emit_notes` never starts it, because `chase_notes` runs only when playback starts or jumps. It reaches every edit that uses `split_clips_at`, such as Split, Insert Silence, Paste Time and a clip dropped over another. Example: A clip at beats 0-8 holds one note from 0 to 8. Split it at beat 4 and play from 0: the note stops at beat 4. Start playback at beat 5 instead and Chase MIDI Notes makes the same note sound, so the clip plays differently depending on where playback starts.

**Fix:** Have the engine chase notes at the start of a clip whose `offset` is above 0, or have `split` give the right piece the remainder of notes held across the cut.

### - [x] 1737. Splitting a clip whose left edge was trimmed into a held note starts that note at the cut, though it was not heard before (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-01 08:14 UTC. A piece cut off a clip remembers where the clip it came from began to play (`ArrClip::chase_from`, saved only when set), and a note begun before that isn't brought in. Every way to cut goes through `ArrClip::cut_off`; Sets saved before play as they did
- **To verify:** `app::cut_tests::a_note_held_across_a_cut_sounds_on` (the clip whose left edge was moved in)

`src/model.rs:886`: `split` always sets `chase`, and `held_notes` (and the engine's `chase_notes`) do not ask whether the note sounded in the left piece. Example: A clip with one note from 0 to 4 has its left edge dragged to beat 1, so the note is silent. Split it at beat 2: from beat 2 the note now sounds. Consolidating beats 2 to 4 writes it into the new clip too.

**Fix:** Give the piece the offset its parent began sounding at (or keep the first offset when the parent has no `chase`) and take only notes begun from there; Consolidate goes the same way through `heard_part`.

### - [x] 1798. Generate > Seed can write notes of the same pitch that overlap each other, so the later note may be cut short (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. A note the Seed generator lays over a running one of the same pitch ends that one first.
- **To verify:** `generated_notes_fit_together`

`src/transform.rs:523`: A note may last two steps while the next step picks a pitch without looking at what still sounds. Example: Seed with Range 1 and Density 100 %: every note has the same pitch and about half are two steps long, so many overlap the next one. In the editor they lie on top of each other, and an instrument that matches note-offs by pitch ends the later note early.

**Fix:** When a pitch is chosen again, end the earlier note of that pitch where the new one starts. Check how the engine pairs the overlapping note-offs, since that was not tested.

### - [x] 1799. Generate > Stacks writes wrong chords when the Set's scale does not have seven notes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 09:07 UTC. Stacks builds on the key's major or minor scale when the Set's has other than seven notes, and says so.
- **To verify:** `generated_notes_fit_together`

`src/transform.rs:538`: The patterns (I-IV-V-I and so on) and the stacked thirds count steps of a seven-note scale, but are applied to whatever scale is set. Example: Scale set to Chromatic in C, Pattern I-IV-V-I, 3 voices: degrees 0, 3, 4 with steps of 2 give C-D-E, D#-F-G and E-F#-G# clusters instead of C, F and G chords, while the label still says I-IV-V-I.

**Fix:** For other scales build the chords from the matching major or minor degrees, or say in the status line that the tool needs a seven-note scale.

### - [ ] 1803. A piece cut from an Arrangement clip plays its unlinked envelopes from the wrong place once it is pasted into a Session slot (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:857`: `into_session_clip` carries the piece's `offset` over as the Start marker, but an unlinked envelope runs on the time since launch (`beat_in_clip`), so the offset is lost for it. Example: A clip has an unlinked 8-beat filter envelope. Split it at beat 6 and copy the right piece into a Session slot. In the Arrangement the piece starts at envelope beat 6; in the slot it starts at envelope beat 0, so the filter moves differently from what was copied.

**Fix:** For each envelope with `unlinked > 0`, rotate its points by `offset % unlinked`, adding the value at the new start and at the wrap and keeping bends with `piece_curve`.

### - [ ] 1804. A copied clip with a Send envelope can drive the wrong return when it is pasted after a return track was deleted (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:4386`: `remove_return` renumbers the Send lanes inside the Set only, and the delete path in `app.rs` does not touch the clipboard. #1458 fixed this for Copy Time (`TimeChunk::sends_to`), not for a copied clip (`Clipboard::Clip` and `Clipboard::Arr`). Example: A Set has returns A, B and C. Copy a clip whose envelope drives Send B (index 1), delete return A, then paste. Index 1 is now the old return C, so the envelope sends the clip to C. With only A and B, the envelope is silently dropped instead of following B.

**Fix:** Keep the returns' ids with the copied clip and remap its Send envelopes on paste, as `sends_to` does. Check a copied track's `sends` and lanes for the same gap.

### - [ ] 1805. A copied track can take its sound from, or send it to, the wrong track when it is pasted after another track was inserted, moved or deleted (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:6631`: Inputs and outputs are kept as tags such as '2-Audio', and `retag_routes` updates them on the Set's own tracks only, not on the track on the clipboard (`Clipboard::Track` and `Clipboard::Tracks`). Example: The tracks are '1 Audio', '2 Audio' and '3 Audio', and track 3 has Audio From '2-Audio'. Copy track 3, select track 1 and insert an audio track. The old track 2 is now '3 Audio' and the original's input follows it to '3-Audio'. Paste at the end: the copy still says '2-Audio', which is now the new empty track, so it records and monitors silence.

**Fix:** Retag the clipboard's tracks in `repair_edit` too, or keep the routed tracks' ids with the copy and write the tags afresh on paste.

### - [ ] 1806. A clip with a 'Jump to N' follow action can jump to the wrong row after scenes are inserted or deleted (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:4365`: `remap_scene_rows` updates clips in Session slots only, so clips in the Arrangement and on the clipboard keep the old row number, and that number counts again once they are in a slot. Example: Create Follow Action Chain on rows 2-4 gives the last clip a Jump to row 2. Copy that clip, insert a scene above the chain, then paste it into a slot. The chain now starts at row 3, but the pasted clip still jumps to row 2, which is another clip or an empty slot, where nothing is launched.

**Fix:** Also remap the Arrangement and take-lane clips (a frozen track's original too) and the clip on the clipboard.

### - [ ] 1808. Consolidate joins only one clip when several Arrangement clips were picked with Ctrl+click (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/editops.rs:854`: `arr_target` uses the time selection or the one focused clip (`shown_clip`) and never looks at `sel.multi()`, although Delete takes all picked clips and docs/09-audio-tools.md says 'selected clips become one'. Example: Click a clip at beats 0-4, Ctrl+click the next one at beats 4-8 on the same track, and press Ctrl+J. Only the second clip is consolidated and the status says 'Consolidated 1 track', so the two clips are still separate.

**Fix:** When several clips are picked, use the time from the first one's start to the last one's end on each picked clip's track.

### - [ ] 1809. Paste Time can put a take's recording on the wrong take lane after a take lane was deleted (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/model.rs:5254`: `TimeChunk::takes` holds the lanes by position only, and `paste_time` puts piece `k` on whatever lane is at `k` now. Example: A track has lanes 'Take 1' and 'Take 2'. Copy Time over both, delete the 'Take 1' lane, then Paste Time. The recording from Take 1 lands on the lane named 'Take 2', and the one from Take 2 goes to a new lane named 'Take 3'.

**Fix:** Keep each lane's name (or an id) with the copied piece, paste onto the lane that matches, and make a new lane with that name when none does.
