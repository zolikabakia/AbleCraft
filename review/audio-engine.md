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

### - [x] 205. Reopening the output at another sample rate drops MIDI out, chase and plug-in state (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. The rebuild keeps the MIDI outputs and their names and Chase MIDI Notes, and hands each hosted plug-in's state to its new instance. Not tried on a device that changes rate.
- **Fixed:** 2026-12-06 02:27 UTC, on top of commit `d1496dd`. With #460 and #470, the rebuild keeps MIDI out, chase, plug-in state and MIDI clock out, and ends the notes sent out.
- **Note:** 2026-12-07 00:59 UTC. The rebuild moved into `Rt::rebuild_at`; `a_new_output_rate_keeps_midi_out_and_the_groove` verifies MIDI out, its port names, Chase and MIDI clock out (and #346, #460, #470). Handing hosted plug-ins their state is still to be tried with a real plug-in.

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

### - [x] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `open()` opens the input again when the output's rate changes.

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [x] 338. Syncing the engine searches the old track list once per track, under the lock (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Each old track is looked for at its own place first (one list made per sync).

`src/engine.rs:2127`: `Rt::sync_with` searches `old_song.all_tracks()` linearly for each track, which grows with the square of the track count, and it runs under the engine lock on every sync, which is every frame of a knob drag. Example: a Set with hundreds of tracks does tracks² uid comparisons per frame while holding the audio lock.

**Fix:** try the same index first, or build a uid-to-index map once outside the per-track loop, ideally before the lock is taken, in `sync_song`.
