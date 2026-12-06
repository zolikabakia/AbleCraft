# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [x] 5. The worker pool allocates on the audio thread (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The jobs a full queue sends back are kept in a fixed array; no allocation.

`src/engine.rs:317`: `let mut mine = vec![];` is filled every block. An allocation on the audio
thread can wait on the memory allocator's lock.

**Fix:** keep a `Vec<DevJob>` in the pool (or in `Rt`) and `clear()` it each block, or run the
local jobs straight from the `jobs` slice by index (`k % (w + 1) == 0`) plus a small fixed array
for the ones a full queue sent back.

### - [ ] 18. Long recordings reallocate the take on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2886`: each take is a `Vec<f32>` grown with `push` in the audio callback, under the
engine lock. Every time it doubles, the whole take is copied there: on a 10-minute stereo take at
48 kHz (about 230 MB) one copy moves about 128 MB in a single callback, tens of milliseconds
against a 1–5 ms buffer, so both the output and the recording glitch.

**Fix:** pass the input to a writer thread through a lock-free ring, or record into fixed chunks
that another thread reserves ahead of time.

### - [ ] 19. The worker threads are started on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2644`: `Pool::new(threads - 1)` is called from `render_chunk`, so the operating
system threads are created (and their names formatted) in the audio callback, under the engine
lock: the first time multithreading starts, and whenever the thread setting changes during
playback. That can take milliseconds and drop a buffer.

**Fix:** build or resize the pool on the interface side (in `sync_with`, or when `perf::THREADS`
changes) and only hand it over under the lock.

### - [ ] 20. Many more allocations on the audio thread every block (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

Beyond #5, the audio thread allocates on every block in: `process_rack` (`src/engine.rs:4432`,
two `vec![0.0; n]` per rack), `mix_out` (`:3367`, `send_vals`), `render_chunk` (`:2587`,
`send_pre`; `:2665`/`:2671`, `taps`/`audio_in`), `modulate` (`:1819`, a clone of `mod_targets`;
`:1701`, `notes`), `input_channels` (`:1660`, a `to_vec` per monitored or Ext track, used at
`:2870`/`:4146`/`:4187`), `expression_msgs` (`:3637`), the Arpeggiator's `keys`/`seq`
(`:1562`–`:1566`), Chord's `shifts` (`:1176`), and `lag_block`/`sline` when a delay length
changes (`:788`/`:3389`). About 750 blocks a second, several allocations each: any wait on the
allocator's lock (the interface freeing a big Set, say) becomes a dropout.

**Fix:** fixed `[f32; CHUNK]` arrays, or scratch buffers kept in `DevRt`/`TrackRt`/`Rt` and cleared
each block. Fix together with #5.

### - [ ] 21. The output waits on a lock shared with the input callback (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2548`: every chunk takes a blocking `lock()` on the sound-card input FIFO, which the
input callback also holds while it pushes a whole buffer and trims it (`:4756`–`:4764`). The input
callback can run on a lower-priority thread, so with an armed or monitored audio track the output
can miss its deadline (priority inversion).

**Fix:** a lock-free single-producer, single-consumer ring for the input; at least `try_lock`, and
count a busy lock as an input underrun.

### - [ ] 23. Launching a scene with a tempo clones the whole Set under the lock (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2203` (`launch_scene`): `(*song).clone()` of the whole Set, and freeing the old
`Arc<Song>`, both happen under the engine lock. The comment on `sync_with` measures this as 27 ms
on the stress-test Set, so the audio callback waits on `rt.lock()` and drops out.

**Fix:** keep the tempo in a field outside `Song`, or use `Arc::make_mut` when the count is 1, or
prepare the new Song before taking the lock, as `sync_song_counted` does.

### - [ ] 24. A Hi-Quality effect on a wider bus allocates on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/oversample.rs:234`: `widen()` pushes new `Lane`s, `big` buffers and key vectors in `process`
when an effect gets more channels than it was prepared for (more than 6), and an effect that was
never prepared runs `prepare_room` there (`:230`).

**Fix:** prepare for the widest bus the engine can send, or have the engine call `prepare` with the
real channel count when it syncs.

### - [ ] 25. The FFT quietly takes a lock, or skips the transform, on bad input (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/fft.rs:222`: `process_with_scratch` falls back to `process()`, which locks `self.scratch`,
when the caller's scratch is too small (a `Scratch::default()`, say), so a spectral effect can
take a mutex on every block without anyone noticing. And `run` returns without transforming when
the buffer is shorter than the plan, so the caller reads its input back as if it were a spectrum.

**Fix:** `debug_assert!` the scratch size instead of falling back to the lock, and make a short
buffer an assertion or an error, not a silent no-op.

### - [ ] 203. A delay or reverb can switch itself off before its echo comes out (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:4306` (`run_effect`) rests an effect after 3 blocks (192 samples) of silence in and out, but a Tempo Echo's first repeat, a reverb's predelay or a frozen echo loop can be silent much longer. A short drum hit into Tempo Echo at 500 ms leaves about 24,000 silent samples before the first repeat, so the effect rests and the echo is lost; its stale buffer then plays at the wrong time when new sound wakes it.

**Fix:** rest only after the output has been quiet for at least the effect's tail (`tail_samples()` plus latency, or the delay buffer's length), and never while Freeze is on.

### - [x] 204. Recording plays at the wrong speed and pitch when input and output rates differ (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The input is opened at the output's rate when the card can; otherwise it is converted as it comes in (`Resample`, tested by `an_input_at_another_rate_is_converted`). Not tried on hardware with two rates.
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #220
- **Fixed:** 2026-12-04 07:33 UTC, with #220 (the rate is followed again after the output device changes rate). Status brought in line on 2026-12-04 18:59 UTC; still not tried on hardware with two rates.

`src/engine.rs:4746`: `start_input` opens the input at its own default rate and `render_chunk` reads one input frame per output frame, with no resampling and no check. A USB microphone at 44.1 kHz with speakers at 48 kHz gives takes that play about 8.8 % fast and high, and the input queue keeps running dry, so monitoring crackles.

**Fix:** open the input at the output's rate (a supported config with `sample_rate == rt.sr`), resample, or refuse with a clear message.

### - [ ] 205. Reopening the output at another sample rate drops MIDI out, chase and plug-in state (Medium)

- **Status:** Fixed in part, see #470
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. The rebuild keeps the MIDI outputs and their names and Chase MIDI Notes, and hands each hosted plug-in's state to its new instance. Not tried on a device that changes rate.

`src/engine.rs:4926`: `*rt = Rt::new(&song, sr)` keeps only the metronome, readout and input queue; `midi_out`, `out_ports`, `clock_ports` and `chase` are lost (the app sets the MIDI ones only at startup). `rt.song` is already the grooved copy, so the groove is applied twice, and hosted plug-ins go back to their last-saved state. Switching from a 44.1 kHz interface to 48 kHz headphones stops external synths and MIDI clock for the rest of the session.

**Fix:** rebuild from the UI's own Set (or `sync_song`) and carry over `midi_out`, `out_ports`, `clock_ports`, `chase` and the device instances, or have the UI apply them again after a reopen.

### - [ ] 207. Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3976`: old chains are matched to new ones by position, and `prepare_devices` (`:3678`) skips device ids the engine already has, so moved devices are created, prepared and analysed in `sync_devices` under the engine lock. The same applies to kit returns (`:3993`) and a device moved to another track or rack. Deleting chain A of [A, B] where B holds a Cycle Blend and a hosted reverb stalls the audio, cuts the reverb tail and loses the plug-in's unsaved state.

**Fix:** pool all of the rack's old chain devices by id before rebuilding, and have `prepare_devices` also prepare devices whose place (track, rack, chain) changed.

### - [ ] 208. Export, freeze and bounce are cut short or padded when the Set has a tempo lane (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:5161`: the length is worked out from the static `song.tempo`, but rendering follows the tempo lane (`render_chunk`, `:2511`); `render_track` (`:5280`) does the same for freeze and bounce. A 64-bar song at 120 BPM that drops to 90 BPM for its second half exports 128 s and misses about the last 32 s.

**Fix:** render until `rt.beat >= end`, then add the tail frames, instead of a fixed frame count.

### - [x] 217. Exporting the loop range leaves out notes that began before the loop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. The export sets `chase_pending` as Play does.

`src/engine.rs:5159`: `export_with` sets `rt.playing = true` directly instead of calling `play()`, so `chase_pending` stays false even with Chase MIDI Notes on. A pad chord held from bar 1 through bar 9, exported with a loop of bars 5–9, has no pad until the next note-on.

**Fix:** set `rt.chase_pending = true` (or call `rt.play()`) after positioning.

### - [x] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `open()` opens the input again when the output's rate changes.

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [x] 221. Starting just past the loop end fires up to a beat of notes at once (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The notes from the loop start are played only when the wrap overshot by at most two frames.
- **Re-checked:** 2026-12-04 14:34 UTC: the fix is in place (`src/engine.rs:2699` plays from the loop start only after a cut at the loop end or an overshoot of at most two frames); still to be verified by a test

`src/engine.rs:2646`: after any wrap (the fix for #17), `e0` is set to `loop_start`, so `emit_notes` plays every note from the loop start up to the wrapped position, all at offset 0. The wrap takes any playhead up to a beat past the end, not only `loop_cut`'s small overshoot. Loop 0–16 with 1/16 hi-hats and the playhead at 16.9 (or the loop end dragged left of the playhead): the hats at 0, 0.25, 0.5 and 0.75 sound together.

**Fix:** move `e0` back only by the overshoot `loop_cut` can leave (when `a0 - loop_start` is under a frame or two of beats); otherwise keep `e0 = a0`.

### - [x] 330. The fix for #319 never takes effect: the loop-end flag is cleared before the wrap (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (`src/engine.rs:2698`, targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The flag is taken only by the block that wraps (and cleared when stopped); the new test, with a tempo lane dropping from 233 to 60 BPM after the loop end, fails without this fix.
- **Reopened:** 2026-12-04 18:59 UTC: the review of the fixes in `d4ce62c` found the fix incomplete, see #353
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. Completed by #353.

`src/engine.rs:2616`: `render` calls `loop_cut`, which sets `cut_at_loop`, and then `render_chunk` for that same cut block, and `render_chunk` clears the flag with `std::mem::take` (line 2698) although that block has not wrapped yet. The next block, the one that wraps, starts at or past the loop end, so `loop_cut` returns early without setting the flag and `from_cut` is always false. Example: an arrangement loop over a 160 BPM section with tempo automation dropping to 70 BPM right after the loop end still skips the loop's first note (#17, #319).

**Fix:** take the flag only when the block wraps (`let from_cut = wrapped && std::mem::take(&mut self.cut_at_loop)`), or set it after `render_chunk` returns; add a test with a tempo lane that drops below half the tempo after the loop end.

### - [x] 332. A playing clip stops when a copy with the same id is added before it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Clips dropped from the library get a new id each time; `sync_with` keeps a playing clip that was renumbered when its row still holds the same clip.

`src/engine.rs:2130`: `Rt::sync` now follows a playing clip by id, and `Song::unique_clip_ids` keeps an id on its first occurrence in track and slot order and renumbers later ones, so when a copy lands earlier, the clip that is playing gets the new id. Dropping a browser clip is one way in (`src/app.rs:3100`-3126): `lib_clips[i]` is cloned with the same id on every drop. Example: drop library clip X on track 3 and launch it, then drop X on track 1: track 3's clip is renumbered, `sync` cannot find it, and it stops. Dropped on the same track above it, the play state moves to the new copy instead.

**Fix:** give every clip placed from the library (and any other copying path) a `new_clip_id()`; also make `sync` fall back to the old slot when the clip there is unchanged, or make `unique_clip_ids` keep ids on clips already in the Set.

### - [x] 338. Syncing the engine searches the old track list once per track, under the lock (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Each old track is looked for at its own place first (one list made per sync).

`src/engine.rs:2127`: `Rt::sync_with` searches `old_song.all_tracks()` linearly for each track, which grows with the square of the track count, and it runs under the engine lock on every sync, which is every frame of a knob drag. Example: a Set with hundreds of tracks does tracks² uid comparisons per frame while holding the audio lock.

**Fix:** try the same index first, or build a uid-to-index map once outside the per-track loop, ideally before the lock is taken, in `sync_song`.

### - [x] 344. Switching off a crashed device can crash the interface (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). `reset` and `all_notes_off` on a failed device run with a panic caught; if either fails again, the device stays switched off.

`src/engine.rs:3979`: `sync_devices` calls `dr.plugin.reset()` (and then `all_notes_off()`) on a faulted device on the interface thread, under the engine lock, with no `catch_unwind`, and that device is already known to panic. Example: a device whose state was damaged by its own panic panics again in `reset()` when the person switches it off to retry it; the interface thread panics while holding the engine lock, and AbleCraft goes down.

**Fix:** wrap `reset()` and `all_notes_off()` in `catch_unwind`; if either panics, keep `faulted` set, or drop the instance and make a new one.

### - [x] 346. After the output device changes rate, the Groove Pool is applied twice (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The engine's grooved copy keeps no Groove Pool, so grooving it again when the output's rate changes changes nothing.

`src/engine.rs:5154`: `open` rebuilds the engine from `(*rt.song).clone()`, which is already the grooved copy, and `Rt::new` grooves it again; the tempo that the tempo lane or the follower moved to is baked in too. Example: a Set with swing on its clips is playing when the output changes from 44.1 to 48 kHz: the notes get the swing twice and sound late until the next edit syncs the engine again.

**Fix:** rebuild from the plain Set (keep it in `Rt`, or have the caller pass it), not from `rt.song`.

### - [x] 345. A crashed device still counts its latency, so its track is out of time (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). A device switched off by a failure counts no latency, as an off device.
- **Reopened:** 2026-12-04 18:59 UTC: the review of the fixes in `d4ce62c` found the fix incomplete, see #358
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. Completed by #358.

`src/engine.rs:2122`: after `fault` switches a device off, its sound passes through with no delay, but `chain_devs_latency` and `dev_latency` in `pdc_for` still count its latency. Example: a lookahead limiter with 5 ms of latency panics on a track; from then on that track arrives 5 ms early against the rest of the Set.

**Fix:** count a faulted device's latency as 0, as an off device is counted, so the waits are worked out again.

### - [x] 350. Play can start a clip that was deactivated while the transport was stopped (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Play doesn't resume a clip that was deactivated meanwhile.

`src/engine.rs:2394`: `play()` turns `tr.resume` into a playing clip without the `!c.active` check `launch` makes, and `sync` follows the resume row by id without checking it either. Example: a clip plays, the transport stops, the person deactivates the clip and presses Play: the clip is silent, but Session View shows it playing, the track leaves the arrangement, and its follow action launches the next clip.

**Fix:** skip a resume slot whose clip is not `active`.

### - [x] 353. The loop-end flag can outlive its block and fire a burst of notes on a later wrap (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. `Rt::cut_at_loop` holds the playhead beat where the cut block ended (set by `render` after every block, `None` unless that block was cut); only the wrap from exactly there counts.

`src/engine.rs:2722`: since the fix for #330, `cut_at_loop` is taken only by a block that wraps and cleared only on stop; `locate()` and turning the loop off do not clear it. A later wrap that `loop_cut` did not cause then still sees `from_cut`, sets `e0` to `loop_start`, and plays every note from the loop start up to the playhead at once (#221 again). Example: a cut falls exactly at the end of an audio callback, so the flag stays set; before the next callback the person clicks the ruler half a beat past the loop end, and the loop's first half beat of notes sounds together.

**Fix:** clear `cut_at_loop` in `locate()` and in any block that does not wrap, or keep the cut's beat and check that `a0` matches it.

### - [x] 355. A different clip with the same name, length and note count takes over the playing one mid-clip (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. The fallback also needs the same pitches in order (timing aside: the engine's copy carries the groove).

`src/engine.rs:2148`: the `same_here` fallback (for #332) treats a clip as the same when its name, length, note count and audio path match, not its notes. Pasting or dropping a different clip with matching details onto the playing slot keeps the track playing from the old position instead of stopping, and `tr.held` is not cleared, so the old clip's held notes keep sounding. Example: "Clip" (4 bars, 16 notes) plays in slot 2 and another "Clip" (4 bars, 16 notes, other pitches) is pasted there.

**Fix:** compare the notes or a content hash, or use the fallback only for clips `Song::unique_clip_ids` renumbered, e.g. by passing its old-to-new id map to `sync`.

### - [x] 357. A device whose `reset()` keeps panicking is retried on every edit, uncounted (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. `DevRt::retry_failed`: one retry per switching off; a failed retry is counted in `DSP_PANICS`.

`src/engine.rs:4002`: while a faulted device is switched off, `faulted` stays set, so every later `sync_devices` (each edit, on the interface thread, under the engine lock) calls `reset()` again inside `catch_unwind`. Each panic runs the panic hook and logs, and `DSP_PANICS` is not counted, so the person is never told. Example: a plug-in that panics in both `process` and `reset` re-panics on every edit while the screen shows it as merely off.

**Fix:** after one failed retry, don't retry until the device is switched on and off again (e.g. a `retried` flag), and count the panic.

### - [x] 358. A crashed rack keeps running while Delay Compensation counts it as 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. A failed rack passes its sound through instead of running `process_rack`, matching its latency of 0.

`src/engine.rs:861`: `dev_latency` now returns 0 for a faulted device (#345), but `run_devices_tuned` (near line 4303) still calls `process_rack` for a rack whenever `d.on`, without checking `d.faulted`. Example: a rack with a lookahead device in one chain faults in `transport_to`; its sound still comes out delayed, but its track is no longer compensated, so it plays late.

**Fix:** pass the sound through instead of calling `process_rack` when `d.faulted`, or keep counting a rack's latency while it still runs.

### - [ ] 462. MIDI Echo allocates on the audio thread as it remembers its echoes (Medium)

- **Status:** Open
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)
- **Re-checked:** 2026-12-06 01:08 UTC, still present (second pass over the fix rounds; also `remove(0)` shifts all 255 entries on every note-on once it is full)

`src/engine.rs:1417`: `echo_copies` starts as an empty Vec (`MidiFxState::default`) and grows by `push` in `midi_fx_timed_apply` on each echoed note-on, up to 256 entries, so the audio callback allocates at each capacity doubling.

**Fix:** reserve the 256 entries when the device's state is made in `sync_devices`, or use a fixed-size array.

### - [ ] 469. A drum pad or kit-return effect that outputs NaN silences the kit for good (Medium)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/engine.rs:4335`: `kit_with_pad_fx` runs pad and return effects through bare `dv.plugin.process` (:4338, :4383) with no `not_a_number_out`, so the new check at :4509 sees the kit's summed NaN and resets the kit instrument, not the poisoned effect. A pad delay holding a NaN zeroes the kit and cuts every drum voice every block, for good.

**Fix:** call `not_a_number_out` (inside `catch_unwind`) on each pad and kit-return effect after it processes, as `process_rack` does for chain devices.

### - [ ] 471. 'N Bars' launches follow the wrong bars while the arrangement loop is on (Medium)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/engine.rs:2309`: `next_bars` finds bar lines from the session clock using the arrangement's time-signature changes, but with the loop on the clock runs on past the loop while the playhead wraps. In a Set that is 4/4 to beat 64 then 3/4, looping beats 0-16, the clock soon passes 64 and '1 Bar' launches land on 3-beat bars, off the 4/4 bars heard, while the metronome's '1 Bar' click follows the playhead.

**Fix:** work out the bar grid from the arrangement position (`self.beat`) and map it back to the clock, or use the signature in force at the playhead.

### - [ ] 472. Switching off a whole rack leaves notes held by a Latch, Arpeggiator, Note Length or Echo inside it (Medium)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/engine.rs:3175`: `let_go_timed` runs only for a timed device that is itself off, or one in a chain of a rack that is on; when the rack itself is off, `apply_midi_rack`/`process_rack` are skipped and its chain devices' `mfx` is never let go. Two notes latched in a MIDI Effect Rack drone after the rack is switched off. Related to #213.

**Fix:** when a rack is off, walk its chains and call `let_go_timed` on each timed MIDI effect.

### - [ ] 473. A Repeat clip with '1 Bar' quantization retriggers every 4 beats, not every bar (Low)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/engine.rs:2977`: '1 Bar' now follows the time signature in `quantized` (#442), but the Repeat path still steps by `q` beats, so in 3/4 a Repeat clip starts on a bar line and then drifts off the 3-beat bars.

**Fix:** use the same bar-line logic (`next_bars`) when `q` is a whole number of bars.

### - [ ] 474. Note-offs from a timed MIDI effect being switched off can come after a later note-on (Low)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/engine.rs:1307`: `let_go_timed` appends note-offs at offset 0 to `tr.events` after they were sorted (:3162) and nothing sorts them again, so an Arpeggiator switched off in the block where a new note-on of the same pitch arrives at offset 200 sends its note-off after that note-on, and the new note is cut at once.

**Fix:** sort `tr.events` by (offset, on) again after `let_go_timed` adds events, or insert them at the front.
