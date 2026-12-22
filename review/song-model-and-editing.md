# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(69).md`](../ISSUES(69).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [ ] 810. Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:45 UTC, commit `42162f48` (Cycle 4 medium review, part 5)

`src/editops.rs:621`: The track comes from `insert_track` (defaults on), so the saved default MIDI track's devices, volume, pan, input and output stay on it; `put_device` only swaps the instrument. With a default MIDI track saved with a Reverb, -6 dB and 30% L, a sliced loop plays through that reverb, quieter and panned. Waits for the person: #265's fix kept the default track on purpose, and whether slices should drop it is an open question (asked 2026-12-21).

**Fix:** Use `insert_plain_track(TrackKind::Midi)`, as stems do (#779), if the person agrees.

### - [ ] 834. Consolidating the end of a long looping MIDI clip can give an empty clip (#750 again: its fix covers only split pieces) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 14:15 UTC, commit `602e14dd` (Cycle 5 medium review, part 5)

`src/editops.rs:172`: `midi_range_clip` passes each overlapping clip to `arr_clip_notes` whole, with its offset at the clip's start, and the 100,000-note cap counts from that start; the loop-wrap envelope walk (from line 255) also starts at pass 0. A 1-beat loop of 64 sixteenths placed for 2,000 beats, consolidated over 1990-2000: the cap is hit near beat 1,563 and the range gets no notes; `replace_range` puts an empty clip where music played.

**Fix:** Cut each clip in `over` to `[at, end)` before walking it (move its start and offset to `at`), so the cap counts from the range. Test: consolidating the last 10 beats of that clip keeps its notes.

### - [ ] 835. After Consolidate, a part from a clip with no envelope stops following the track's automation (came in with the #154/#613/#666 fixes) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 14:15 UTC, commit `602e14dd` (Cycle 5 medium review, part 5)

`src/editops.rs:199`: Where a clip had no lane, Consolidate fills in the track's static value (`target.current_norm(self)`), and a clip envelope overrides track automation in the engine, so the new envelope pins the static pan or parameter where the track's lane used to move it. Clip A has a Pan envelope, clip B none under a track Pan sweep: after consolidating A+B, B's part sits at centre.

**Fix:** In those gaps use the track lane's value at that beat (`t.auto_lane(target).map(|l| l.value_at(beat))`), static value as fallback. Test: the consolidated part from B follows the track lane's sweep.

### - [x] 836. The 3-minute demo stacks clips on top of each other on its Drums track (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 14:15 UTC, commit `602e14dd` (Cycle 5 medium review, part 5)
- **Fixed:** 2026-12-22 13:57 UTC. The crash that opens bars 32, 64 and 80 is in that section's first 4-bar pass of its beat (`with_crash`), and the beat loops on from bar 36/68/84 in a clip of its own: the same notes at the same times, no clips stacked (`src/demo_song3.rs`).
- **To verify:** `demo_song3::tests::no_built_in_demo_stacks_clips` (both built-in demos; fails with a clip stacked again; also checks the crash still opens the three bars).

`src/demo_song3.rs:216`: "Crash" and "Beat Full" (and "Beat" at bar 80) both start at bars 32, 64 and 80 on the same track. The editors never allow this: arrangement tests assert no overlap, and selection, split and `clip_env_at` (first clip covering a beat) assume one clip at a time. At bar 32 two clips draw over each other, a click edits only one, and the hidden clip's envelopes are never read.

**Fix:** Put the crash note inside the Beat Full and Beat clips, or move the crash to a track of its own. Test: no two clips overlap on any track of any built-in demo.
