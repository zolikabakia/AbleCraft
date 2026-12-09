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

### - [x] 522. Separate Stems on a deactivated clip makes silent, deactivated stems (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)
- **Fixed:** 2026-12-09 15:30 UTC, on top of commit `289c039`. Separate Stems switches each stem's clip on, even when the source clip was switched off.

`src/editops.rs:476`: each stem is a clone of the source clip, `active` included, so a deactivated source gives four new tracks with inactive clips, while the source is switched off and the message says the stems sound as it did.

**Fix:** Set `c.active = true` on each stem copy, or refuse a deactivated source.

### - [x] 525. The Tempo Follower can jump on one fresh estimate after a silence (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:40 UTC, commit `f953797` (medium review of part 5, song model and editing)
- **Fixed:** 2026-12-09 15:30 UTC, on top of commit `289c039`. The Tempo Follower forgets a far estimate waiting for its second when an estimate comes back empty, and the first tempo also needs two estimates that agree. Test a_jump_needs_two_estimates_that_agree.

`src/follow.rs:161`: a far estimate stored in `pending` is never cleared while estimates return None (silence, or activity under the threshold), so minutes later one new estimate that happens to agree with it counts as the second in a row; the very first estimate is also taken unconfirmed, against the module doc's rule that a jump needs two estimates in a row. Following at 120 BPM, a noisy 90 is stored, a minute of silence passes, the first beat heard reads 91, and the tempo jumps to 90.5.

**Fix:** Clear `pending` whenever `estimate()` returns None (or give it an age limit), and require agreement before the first tempo too.
