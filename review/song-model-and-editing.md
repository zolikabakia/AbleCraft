# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(145).md`](../ISSUES(145).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1737. Splitting a clip whose left edge was trimmed into a held note starts that note at the cut, though it was not heard before (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-01 (separate reviewer), partial:** Test `app::cut_tests::a_note_held_across_a_cut_sounds_on` fails with the engine's limit out and with `held_notes`' limit out, so the split itself is right. But `App::stretch_place` (src/clippanel.rs:318) scales only `offset` when the piece is stretched (Stretch x2 and /2; the same call serves Seg. BPM), not the new `chase_from`. Run: a clip trimmed to beat 3 with notes from 2 (silent) and 3.5 (held), split at clip beat 5. After x2 the silent note sounds from the cut (the old fault); after /2 the held note, heard before, is silent (new with this fix). Fix: `c.chase_from *= k` beside `c.offset *= k`, and a test that stretches a split piece of a trimmed clip and listens.
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-01 08:14 UTC. A piece cut off a clip remembers where the clip it came from began to play (`ArrClip::chase_from`, saved only when set), and a note begun before that isn't brought in. Every way to cut goes through `ArrClip::cut_off`; Sets saved before play as they did
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: Stretch and Seg. BPM move `chase_from` with `offset`
- **To verify:** `app::cut_tests::a_note_held_across_a_cut_sounds_on` (the clip whose left edge was moved in); for the last fix: `app::cut_tests::a_stretched_piece_keeps_what_it_holds` (x2 and /2, by the buttons, listened to)

`src/model.rs:886`: `split` always sets `chase`, and `held_notes` (and the engine's `chase_notes`) do not ask whether the note sounded in the left piece. Example: A clip with one note from 0 to 4 has its left edge dragged to beat 1, so the note is silent. Split it at beat 2: from beat 2 the note now sounds. Consolidating beats 2 to 4 writes it into the new clip too.

**Fix:** Give the piece the offset its parent began sounding at (or keep the first offset when the parent has no `chase`) and take only notes begun from there; Consolidate goes the same way through `heard_part`.

### - [x] 1803. A piece cut from an Arrangement clip plays its unlinked envelopes from the wrong place once it is pasted into a Session slot (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. A piece put in a slot begins its unlinked envelopes where they were at the cut, bends and jumps kept
- **To verify:** `app::song_edit_tests::a_piece_in_a_slot_keeps_its_unlinked_envelopes_place`

`src/model.rs:857`: `into_session_clip` carries the piece's `offset` over as the Start marker, but an unlinked envelope runs on the time since launch (`beat_in_clip`), so the offset is lost for it. Example: A clip has an unlinked 8-beat filter envelope. Split it at beat 6 and copy the right piece into a Session slot. In the Arrangement the piece starts at envelope beat 6; in the slot it starts at envelope beat 0, so the filter moves differently from what was copied.

**Fix:** For each envelope with `unlinked > 0`, rotate its points by `offset % unlinked`, adding the value at the new start and at the wrap and keeping bends with `piece_curve`.

### - [x] 1804. A copied clip with a Send envelope can drive the wrong return when it is pasted after a return track was deleted (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. What is copied remembers the returns of its Set, and its Send envelopes follow them when it is pasted, also after an undo; a copied track's sends and lanes too. In another Set it goes by its numbers as before
- **To verify:** `app::song_edit_tests::a_copy_follows_what_it_names`

`src/model.rs:4386`: `remove_return` renumbers the Send lanes inside the Set only, and the delete path in `app.rs` does not touch the clipboard. #1458 fixed this for Copy Time (`TimeChunk::sends_to`), not for a copied clip (`Clipboard::Clip` and `Clipboard::Arr`). Example: A Set has returns A, B and C. Copy a clip whose envelope drives Send B (index 1), delete return A, then paste. Index 1 is now the old return C, so the envelope sends the clip to C. With only A and B, the envelope is silently dropped instead of following B.

**Fix:** Keep the returns' ids with the copied clip and remap its Send envelopes on paste, as `sends_to` does. Check a copied track's `sends` and lanes for the same gap.

### - [x] 1805. A copied track can take its sound from, or send it to, the wrong track when it is pasted after another track was inserted, moved or deleted (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. A copied track's input and output follow the tracks they named, those cut and pasted together among themselves; one that is gone is cleared, as in the Set
- **To verify:** `app::song_edit_tests::a_copy_follows_what_it_names`

`src/model.rs:6631`: Inputs and outputs are kept as tags such as '2-Audio', and `retag_routes` updates them on the Set's own tracks only, not on the track on the clipboard (`Clipboard::Track` and `Clipboard::Tracks`). Example: The tracks are '1 Audio', '2 Audio' and '3 Audio', and track 3 has Audio From '2-Audio'. Copy track 3, select track 1 and insert an audio track. The old track 2 is now '3 Audio' and the original's input follows it to '3-Audio'. Paste at the end: the copy still says '2-Audio', which is now the new empty track, so it records and monitors silence.

**Fix:** Retag the clipboard's tracks in `repair_edit` too, or keep the routed tracks' ids with the copy and write the tags afresh on paste.

### - [x] 1806. A clip with a 'Jump to N' follow action can jump to the wrong row after scenes are inserted or deleted (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. Jump follow actions of clips in the Arrangement, in take lanes and in a frozen track's original follow their row, and a copied clip's when it is pasted
- **To verify:** `app::song_edit_tests::a_copy_follows_what_it_names`

`src/model.rs:4365`: `remap_scene_rows` updates clips in Session slots only, so clips in the Arrangement and on the clipboard keep the old row number, and that number counts again once they are in a slot. Example: Create Follow Action Chain on rows 2-4 gives the last clip a Jump to row 2. Copy that clip, insert a scene above the chain, then paste it into a slot. The chain now starts at row 3, but the pasted clip still jumps to row 2, which is another clip or an empty slot, where nothing is launched.

**Fix:** Also remap the Arrangement and take-lane clips (a frozen track's original too) and the clip on the clipboard.

### - [x] 1808. Consolidate joins only one clip when several Arrangement clips were picked with Ctrl+click (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. With several clips picked, Consolidate (and Consolidate Time's other callers of `arr_target`) takes the time from the first one's start to the last one's end on their tracks
- **To verify:** `app::song_edit_tests::consolidate_joins_the_clips_picked`

`src/editops.rs:854`: `arr_target` uses the time selection or the one focused clip (`shown_clip`) and never looks at `sel.multi()`, although Delete takes all picked clips and docs/09-audio-tools.md says 'selected clips become one'. Example: Click a clip at beats 0-4, Ctrl+click the next one at beats 4-8 on the same track, and press Ctrl+J. Only the second clip is consolidated and the status says 'Consolidated 1 track', so the two clips are still separate.

**Fix:** When several clips are picked, use the time from the first one's start to the last one's end on each picked clip's track.

### - [x] 1809. Paste Time can put a take's recording on the wrong take lane after a take lane was deleted (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 10:26 UTC. Copied time knows its take lanes by an id, else by name; for one deleted since, a new lane of that name is made
- **To verify:** `app::song_edit_tests::pasted_time_finds_its_take_lanes`

`src/model.rs:5254`: `TimeChunk::takes` holds the lanes by position only, and `paste_time` puts piece `k` on whatever lane is at `k` now. Example: A track has lanes 'Take 1' and 'Take 2'. Copy Time over both, delete the 'Take 1' lane, then Paste Time. The recording from Take 1 lands on the lane named 'Take 2', and the one from Take 2 goes to a new lane named 'Take 3'.

**Fix:** Keep each lane's name (or an id) with the copied piece, paste onto the lane that matches, and make a new lane with that name when none does.
