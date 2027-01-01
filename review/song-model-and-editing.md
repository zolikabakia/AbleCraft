# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(119).md`](../ISSUES(119).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 1607. Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did' (High)

- **Status:** Fixed in part
- **Validation 2027-01-01 (separate reviewer), partial:** Test `app::cut_tests::a_note_held_across_a_cut_sounds_on` fails with the chase at a piece's start out, but it cuts only at beat 10 at 120 BPM. At other ordinary places the held note is still silent after the cut: 3 of 63 quarter-beat cuts at 120 BPM (2.5, 2.75, 3.0), 4 at 100 and 4 to 6 at 128 BPM, and other ones once the song loops. Cause: in `play_part` (src/engine.rs:6044) `((s - e0) / bpf) as usize` rounds 31.9999 down to 31, so in `chase_notes` (the check `h.1 > from + bpf`, about src/engine.rs:7985) the left piece's note, ending at frame 32, counts as still sounding and the right piece's is left out. Fix: round the cut's frame as the note's end is (add 1e-6 before the cast), or let a note ending within two frames not hold the pitch; test every quarter beat at several tempos, and with the song looped over the cut.
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. The right piece of a split carries a mark (`ArrClip::chase`, saved only when set), and the engine starts the notes held across its start, as Chase MIDI Notes does. Every edit that cuts clips goes through `ArrClip::split`. A clip made shorter by its edge, and Sets saved before, play as they did. A piece pasted into a slot gets the rest of the held notes as notes of its own, unless it runs over its loop's end (there only the loop fits in a slot, as before)
- **To verify:** `app::cut_tests::a_note_held_across_a_cut_sounds_on` (Split, Split twice, Insert Silence, Consolidate, Consolidate Time to New Scene, pasted into a slot; played once, looped, a loop inside the clip; from the start, from the cut and after it), `app::cut_tests::a_clip_cut_short_by_its_edge_begins_as_it_did`

`src/model.rs:814`: The left piece ends the note at its edge. The right piece only has an offset past the note's start, and the engine's `emit_notes` never starts it, because `chase_notes` runs only when playback starts or jumps. It reaches every edit that uses `split_clips_at`, such as Split, Insert Silence, Paste Time and a clip dropped over another. Example: A clip at beats 0-8 holds one note from 0 to 8. Split it at beat 4 and play from 0: the note stops at beat 4. Start playback at beat 5 instead and Chase MIDI Notes makes the same note sound, so the clip plays differently depending on where playback starts.

**Fix:** Have the engine chase notes at the start of a clip whose `offset` is above 0, or have `split` give the right piece the remainder of notes held across the cut.

### - [ ] 1737. Splitting a clip whose left edge was trimmed into a held note starts that note at the cut, though it was not heard before (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/model.rs:886`: `split` always sets `chase`, and `held_notes` (and the engine's `chase_notes`) do not ask whether the note sounded in the left piece. Example: A clip with one note from 0 to 4 has its left edge dragged to beat 1, so the note is silent. Split it at beat 2: from beat 2 the note now sounds. Consolidating beats 2 to 4 writes it into the new clip too.

**Fix:** Give the piece the offset its parent began sounding at (or keep the first offset when the parent has no `chase`) and take only notes begun from there; Consolidate goes the same way through `heard_part`.

### - [ ] 1798. Generate > Seed can write notes of the same pitch that overlap each other, so the later note may be cut short (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/transform.rs:523`: A note may last two steps while the next step picks a pitch without looking at what still sounds. Example: Seed with Range 1 and Density 100 %: every note has the same pitch and about half are two steps long, so many overlap the next one. In the editor they lie on top of each other, and an instrument that matches note-offs by pitch ends the later note early.

**Fix:** When a pitch is chosen again, end the earlier note of that pitch where the new one starts. Check how the engine pairs the overlapping note-offs, since that was not tested.

### - [ ] 1799. Generate > Stacks writes wrong chords when the Set's scale does not have seven notes (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/transform.rs:538`: The patterns (I-IV-V-I and so on) and the stacked thirds count steps of a seven-note scale, but are applied to whatever scale is set. Example: Scale set to Chromatic in C, Pattern I-IV-V-I, 3 voices: degrees 0, 3, 4 with steps of 2 give C-D-E, D#-F-G and E-F#-G# clusters instead of C, F and G chords, while the label still says I-IV-V-I.

**Fix:** For other scales build the chords from the matching major or minor degrees, or say in the status line that the tool needs a seven-note scale.
