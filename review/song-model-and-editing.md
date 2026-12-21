# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 751. Duplicate Loop on a clip that doesn't loop, with its End marker before its length, plays the never-heard part between the halves (#663's fix brought it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#663's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.
- **Fixed:** 2026-12-21 21:59 UTC. On top of commit a5d7391d. The cause: #663's fix moved the End marker on by the span copied, but for a clip with Loop off that span was still 0 to the clip's length, not the part that plays, so the part past the End (never heard) came to play between the two halves. Now duplicate_loop doubles the part that plays - the loop, or with Loop off Start to the End marker: its notes and linked envelope points go right after it, what lay after it (the never-heard notes and points past the End too) moves on by the same span and stays past the new End, and the End marker moves to the new end
- **To verify:** model::routing_tests::duplicate_loop_doubles_start_to_end_when_the_loop_is_off (an 8-beat clip with Loop off, End at 4, a note past the End, through duplicate_loop, which the clip panel's Duplicate button calls: fails without the fix, it plays to 12 with the never-heard note at 5)

`src/model.rs:2042`: The span copied is the whole length and the End marker moves by it, so the part between the old End and the length now plays between the two halves (the End-marker move came with #663's fix, commit `dcece105`). Example: a non-looping 8-beat clip with End at 4; after Duplicate Loop, length 16 and End 12: playback runs 0-4, the never-heard 4-8, then the copy of 0-4, instead of 0-4 twice.

**Fix:** For a clip that doesn't loop, use start to End as the span: copy only the notes inside it, place them right after the End marker, and move the End marker by that span; a test.

### - [x] 752. Consolidating warped audio under a tempo lane can freeze the window: each warp pin measures from the range start (#718's fix brought it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:45 UTC, commit `f2493cbc` (medium review of part 5, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#718's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.
- **Fixed:** 2026-12-21 22:03 UTC. On top of commit 5f9a7f48. The cause: #718's fix pinned each beat of the consolidated audio by measuring it from the range's start (secs_between from the start for every pin), so the work grew with the square of the range: a 4,096-beat range under a tempo lane was about 134 million lane lookups on the window's thread. Now the pins are built in one running pass (editops::warp_pins, which render_audio_range calls): each is measured on from the one before, so the lane is looked up about once per sixteenth of the range
- **To verify:** editops::tests::warp_pins_measure_on_from_pin_to_pin (a 512-beat range under a tempo lane: the lane lookups counted, and the pins checked against measuring from the start; fails without the fix, 2,093,567 lookups)

`src/editops.rs:793`: Each pin calls `secs_between(&self.song, at, at + b)` from the range start (added with #718's fix, commit `bbbea975`), which steps 1/16 beat at a time and looks up the lane each step; with up to 4096 pins that is quadratic, on the UI thread. Example: a 2000-beat warped range under a tempo lane: about 2000 pins x up to 32,000 steps x a linear `tempo_at`: Ctrl+J hangs the window for seconds or more.

**Fix:** Build the pins in one running pass (add seconds from the previous pin to the next) or measure only between neighbouring pins; a test that counts the lane lookups.
- **Re-checked:** 2026-12-21 04:35 UTC, cycle 3 review: found again, still present (`src/editops.rs:850`: `secs_between` from the range start for every pin; a 4,096-beat range is about 134 M `tempo_at` calls on the interface thread). Still held back.

### - [x] 778. Consolidating a long dense looping clip still drops whole notes for the full length: the first notes use up the note limit (#750 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:35 UTC, commit `b485b7b8` (Cycle 3 medium review, part 5)
- **Fixed:** 2026-12-21 22:08 UTC. On top of commit c9b1475e. The cause: #750's fix skipped the loop passes that are never heard, but arr_clip_notes still went note by note, each note with all its passes, under one shared 100,000-note limit, so a loop needing more than the limit gave the first notes every pass and the last ones none - missing for the whole length. Now the first time through is placed note by note, and then the loop's passes one after another (from the first pass heard), each with all its notes: the limit ends the range in time, every pitch there up to it
- **To verify:** editops::tests::a_loop_past_the_note_limit_keeps_every_pitch_until_it_ends (a 1-beat loop of 64 pitches placed for 2,000 beats through arr_clip_notes, which Consolidate uses: fails without the fix, pitch 50 last plays at beat 50 of 2,000)

`src/editops.rs:101`: `arr_clip_notes` loops over notes on the outside and their passes on the inside with one shared `passes` counter capped at `MAX_GEN_NOTES` (100,000); #750's fix (`first_heard_pass`) skips unheard passes but keeps that order. A 1-beat loop of 64 sixteenths placed for 2,000 beats needs 128,000 notes: the first ~50 notes get all 2,000 passes and the last ~14 get none, so those hits are missing all the way through, with no message.
- **Held back:** 2026-12-21 UTC. It came back after a fix (#750 again: the same notes lost on Consolidate), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Loop over passes on the outside and notes on the inside, or cap by time, so the limit cuts off the end of the range and not some pitches. Test: a loop needing more than the cap keeps every pitch up to where the cap ends it.
