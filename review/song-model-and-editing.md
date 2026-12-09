# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

### - [x] 60. The tempo follower does heavy work on the audio thread once a second (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`
- **Fixed:** 2026-12-08 01:46 UTC, on top of commit `394002a`. The tempo follower is made and let go on the screen's side (`Rt::set_follow`); its estimates work in space made up front; its hop scales with the rate, so an estimate costs the same at any rate; `lag_lo` is at least 1.

`src/follow.rs:82`: `TempoFollower::estimate` runs inside `feed` from `render_chunk`
(`src/engine.rs:2527`) once a second, allocates two `Vec`s and computes a whole autocorrelation in
one block (at 192 kHz about 3 million multiply-adds); `TempoFollower::new` allocates its ring on
that thread too. A dropout once a second on a small buffer. Separately, `lag_lo - 1` underflows when
`lag_lo` is 0 (a sample rate below about 853 Hz).

**Fix:** keep the buffers allocated up front, spread the correlation over several blocks or move it
to a worker thread, and use `lag_lo.max(1)`.

### - [x] 153. Consolidated audio drifts out of time when the tempo changes (Medium)

- **Status:** Fixed in part, see #518
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)
- **Fixed:** 2026-12-08 02:33 UTC, on top of commit `394002a`. Consolidated audio is warped at the tempo it was rendered at when the clips it replaces were warped, so it stays in time when the tempo changes (it is rendered at the fixed tempo, so it is sized by it).
- **Note:** 2026-12-09 07:40 UTC. Consolidate still renders at the wrong tempos and cuts to the wrong length when the Set has a tempo lane: see #518.

`src/editops.rs:520` (`render_audio_range`) makes the new clip with `Clip::midi`, so warping is off,
though the clips it replaced usually followed the tempo; it also sizes the result by the fixed tempo
and ignores a tempo lane. Consolidate two warped loops, change 120 to 100 BPM: the consolidated clip
runs more than a bar ahead by bar 8. Consolidate Time to New Scene uses the same path.

**Fix:** set `warp = true` and `warp_bpm = s.tempo` on the new clip, and size it by the tempo lane.

### - [x] 266. Audio Quantize throws away hand-placed warp markers (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-08 02:33 UTC, on top of commit `394002a`. Audio Quantize keeps every warp marker there already, hand-placed ones included, and pins the hits between them in order, leaving a hit right at a kept marker to it.

`src/editops.rs:153`: `quantize_audio` starts `pins` from the beat-0 markers only and overwrites `c.warp_markers` with them plus the hit pins, so markers at beats 8 and 12 on a warped vocal disappear and the audio between is stretched differently. Only Undo brings them back.

**Fix:** keep the existing markers and add hit pins between them (skipping hits too close to a kept marker), or ask before replacing them.

### - [x] 272. Slice to New MIDI Track slices audio the clip never plays (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)
- **Fixed:** 2026-12-08 02:33 UTC, on top of commit `394002a`. Slice to New MIDI Track slices a slot clip to its End, and an arrangement clip from where its play begins through its loop to its End or loop end, not audio it never plays.

`src/editops.rs:231`: a slot clip is sliced from the start marker to `c.length`, ignoring a non-looping clip's End (`clip_end`), and a looping arrangement clip longer than its loop reads straight through the audio instead of wrapping as `clip_pos` does. An 8-beat clip with End at 4 makes 8 pads, 4 of unheard audio.

**Fix:** map beats through `clip_pos`/`clip_end` before `audio_secs`.

### - [x] 155. The Showcase's Info text gets the Fill's follow action backwards (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/demo.rs:86` says the Fill is followed by the next clip, but the code sets
`FollowAction::Previous` (`:292`).

**Fix:** change the text, or use `FollowAction::Next`.

### - [x] 148. Save as Default Set drops hosted plug-ins' settings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Save as Default Set writes `set_json`, with hosted plug-ins' state.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/actions.rs:278` writes `serde_json::to_string(&self.song)` directly instead of `set_json_of`
(`src/app.rs:3687`), which first asks each running plug-in for its state. File > New then opens
those plug-ins at their initial patch.

**Fix:** use `self.set_json()` (or `write_set`), as `save_template` does.

### - [x] 265. Slice to New MIDI Track can make a track with two instruments (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/editops.rs:318`: `insert_track` applies the saved default MIDI track's devices, then the slicer pushes a drum kit after them. With a Poly Synth as the default, the new track holds [Poly Synth, Drum Sampler Kit] and the slices are wrong or not heard. The same as #236 for Convert.

**Fix:** drop the instruments from the new track before adding the kit, or put the kit in the instrument's place.

### - [ ] 518. Consolidate gives out-of-time audio in a Set with a tempo lane (#153's fix doesn't reach it) (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/editops.rs:597`: `render_audio_range` moves the clips back by `at` but leaves the Main track's tempo lane where it is (`render_track` keeps it, #208), so the render plays at the tempos of beats 0..len instead of at..at+len; it also cuts the result to `len * 60 / s.tempo` seconds with the Set's fixed tempo and sets `warp_bpm` to it. With a tempo lane from 120 BPM at beat 0 to 140 BPM at beat 64, consolidating audio at beats 64..80 renders it at about 120 BPM and cuts it to 8 s where that range lasts about 6.9 s: the new clip is stretched against what was there and padded or cut at the end.

**Fix:** Move a copy of the tempo lane back by `at` too (or render in place and slice), size the frames with `secs_between(song, at, at + len)`, and pick the warp tempo to match.

### - [ ] 519. Consolidating MIDI puts clip envelope points where the clip was never heard (#154 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/editops.rs:109`: `midi_range_clip` moves each point by one fixed amount and only checks it lands in 0..len, so points from a trimmed-off part of a clip land over a neighbouring clip's time; a looping clip's envelope isn't repeated for later passes as its notes are in `arr_clip_notes`; and the shift assumes the clip position is `st + offset`, wrong once `offset` is past the loop end (the right half of a split looping clip). Clip A, 8 beats with a Volume point at beat 3, trimmed to 0..2, then clip B at 2..4: consolidating 0..4 puts A's point at 3, changing B's volume; a 1-beat looping clip placed for 4 beats keeps its envelope for the first beat only.

**Fix:** Keep only points that land inside [c.start - at, c.start + c.len - at), and map them with `clip_pos` per loop pass as `arr_clip_notes` maps notes.

### - [ ] 520. Insert, Delete, Cut, Paste and Duplicate Time on a frozen track are undone by Unfreeze (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/model.rs:3477` (and `delete_time_in` at 3438): `delete_time_in` and `insert_time_in` touch only `t.arrangement`, `t.takes` and `t.auto`, not the original the frozen track keeps for Unfreeze, and `unfreeze_track` (`src/app.rs:5134`) restores `orig.arrangement` and the original's device lanes at their old beats. Freeze a MIDI track with a clip at bar 9, Insert Silence of 4 bars at bar 1: the frozen audio moves to bar 13; Unfreeze, and the MIDI clip and its device automation are back at bar 9, out of line with every other track.

**Fix:** Apply the same edit to `t.frozen.as_deref_mut()` (its arrangement, takes and automation) in both functions, as `every_lane_list` and `fix` already reach into the frozen original.

### - [ ] 521. Audio Quantize turns warping on and sets the clip's tempo even when it pins no hits (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/editops.rs:206`: the clip is changed before the onsets are found, so quantizing an unwarped clip with no clear hits (or all hits skipped) returns 0 and shows nothing, but the clip now follows the Set's tempo and a later tempo change stretches it.

**Fix:** Find the hits and `placed` first, and set `warp` and `warp_bpm` only when at least one marker is added.

### - [ ] 522. Separate Stems on a deactivated clip makes silent, deactivated stems (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/editops.rs:476`: each stem is a clone of the source clip, `active` included, so a deactivated source gives four new tracks with inactive clips, while the source is switched off and the message says the stems sound as it did.

**Fix:** Set `c.active = true` on each stem copy, or refuse a deactivated source.

### - [ ] 523. Slice to New MIDI Track's '1 Bar' uses the Set's base time signature (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/editops.rs:345`: '1 Bar' mode uses `song.bar_len()`, ignoring time signature changes at the clip's place and the clip's own `sig`. In a 4/4 Set with a change to 3/4 at bar 9, slicing an audio clip at bar 9 by '1 Bar' cuts every 4 beats, so the slices straddle the 3-beat bars.

**Fix:** Use `clip_bar_len(&clip)`, or `bar_info` at the clip's arrangement start when a signature change applies.

### - [ ] 524. Slice to New MIDI Track doesn't keep the source clip's loop (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/editops.rs:372`: the new MIDI clip copies `looping` but keeps `Clip::midi`'s loop start of 0 and runs from b0, and in the Arrangement it is placed with length b1-b0, capped at the loop end. A looping audio clip with a 2-beat intro (start 0, loop start 2, length 8) filling 32 beats gives a MIDI clip placed for 8 beats - beats 8..32 go silent - and in a slot the intro slices replay on every loop.

**Fix:** Set the MIDI clip's `loop_start` to `(clip.loop_start - b0).max(0)` and place the arrangement clip with `a.len`, so it loops like the original.

### - [ ] 525. The Tempo Follower can jump on one fresh estimate after a silence (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)

`src/follow.rs:161`: a far estimate stored in `pending` is never cleared while estimates return None (silence, or activity under the threshold), so minutes later one new estimate that happens to agree with it counts as the second in a row; the very first estimate is also taken unconfirmed, against the module doc's rule that a jump needs two estimates in a row. Following at 120 BPM, a noisy 90 is stored, a minute of silence passes, the first beat heard reads 91, and the tempo jumps to 90.5.

**Fix:** Clear `pending` whenever `estimate()` returns None (or give it an age limit), and require agreement before the first tempo too.
