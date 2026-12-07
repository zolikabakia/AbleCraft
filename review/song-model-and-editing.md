# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

### - [ ] 60. The tempo follower does heavy work on the audio thread once a second (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:32 UTC, commit `98281ca`

`src/follow.rs:82`: `TempoFollower::estimate` runs inside `feed` from `render_chunk`
(`src/engine.rs:2527`) once a second, allocates two `Vec`s and computes a whole autocorrelation in
one block (at 192 kHz about 3 million multiply-adds); `TempoFollower::new` allocates its ring on
that thread too. A dropout once a second on a small buffer. Separately, `lag_lo - 1` underflows when
`lag_lo` is 0 (a sample rate below about 853 Hz).

**Fix:** keep the buffers allocated up front, spread the correlation over several blocks or move it
to a worker thread, and use `lag_lo.max(1)`.

### - [x] 148. Save as Default Set drops hosted plug-ins' settings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Save as Default Set writes `set_json`, with hosted plug-ins' state.

`src/actions.rs:278` writes `serde_json::to_string(&self.song)` directly instead of `set_json_of`
(`src/app.rs:3687`), which first asks each running plug-in for its state. File > New then opens
those plug-ins at their initial patch.

**Fix:** use `self.set_json()` (or `write_set`), as `save_template` does.

### - [ ] 153. Consolidated audio drifts out of time when the tempo changes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:520` (`render_audio_range`) makes the new clip with `Clip::midi`, so warping is off,
though the clips it replaced usually followed the tempo; it also sizes the result by the fixed tempo
and ignores a tempo lane. Consolidate two warped loops, change 120 to 100 BPM: the consolidated clip
runs more than a bar ahead by bar 8. Consolidate Time to New Scene uses the same path.

**Fix:** set `warp = true` and `warp_bpm = s.tempo` on the new clip, and size it by the tempo lane.

### - [ ] 266. Audio Quantize throws away hand-placed warp markers (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/editops.rs:153`: `quantize_audio` starts `pins` from the beat-0 markers only and overwrites `c.warp_markers` with them plus the hit pins, so markers at beats 8 and 12 on a warped vocal disappear and the audio between is stretched differently. Only Undo brings them back.

**Fix:** keep the existing markers and add hit pins between them (skipping hits too close to a kept marker), or ask before replacing them.

### - [ ] 271. Every loaded sample is kept in memory twice (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)

`src/model.rs:412`: `AudioData::new` keeps the channels in `ch` and clones them into `sample.channels`, so 2 GB of decoded stems needs 4 GB and a large Set runs out of memory on an 8 GB machine where it would fit.

**Fix:** keep the samples once: have `ch` read through `sample.channels`, or move it into the `SampleBuffer` and drop the field.

### - [ ] 272. Slice to New MIDI Track slices audio the clip never plays (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:30 UTC, commit `53c9200` (part 5, third pass)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)

`src/editops.rs:231`: a slot clip is sliced from the start marker to `c.length`, ignoring a non-looping clip's End (`clip_end`), and a looping arrangement clip longer than its loop reads straight through the audio instead of wrapping as `clip_pos` does. An 8-beat clip with End at 4 makes 8 pads, 4 of unheard audio.

**Fix:** map beats through `clip_pos`/`clip_end` before `audio_secs`.

### - [ ] 385. The selection check hashes every note of the selected clip each frame (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:01 UTC, commit `db0b913` (targeted review of the song model and editing: `model`, `editops`, `selkeep`, `actions`)

`src/selkeep.rs:179`: `keep` runs once a frame and always calls `notes_check`, which allocates a mask the size of the note list and hashes every note, outside the edit-count check. With a 200,000-note clip selected, every idle frame allocates 200 KB and hashes 200,000 notes.

**Fix:** compute `notes_check` only when `edit_gen` changed or the picks or clip were set; otherwise reuse `m.notes_check`.
