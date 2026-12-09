# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 20. Many more allocations on the audio thread every block (Medium)

- **Status:** Fixed in part, see #571
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-07 13:10 UTC, still present; also, when tracks are shared out over threads, each wave builds its `jobs` list (`Vec::with_capacity`, `src/engine.rs:3446`) and a `here` list. The pool itself no longer allocates (#5, verified by `the_pool_asks_for_no_memory`); that test can grow into one of a whole `render` once these are fixed.
- **Fixed:** 2026-12-08 15:10 UTC, on top of commit `394002a`. Playing asks for no memory block after block: the sends' levels and the returns' Pre switches are read in place, the rack's sums are fixed arrays and its chains keep their note lists, the modulators read their targets and the notes in place, the Arpeggiator and Chord keep or fix their lists, the controller messages go in the track's own list and a fixed set (`ExprMsgs`), and the input is copied into fixed arrays (`input_channels`). Still allocating: the Delay Compensation lines when a delay's length changes (an edit, not every block).
- **Note:** 2026-12-09 17:38 UTC. Routing between tracks (Audio From, Audio To, a sidechain source's first block) still allocates every block, which `playing_asks_for_no_memory` doesn't cover: see #571.
- **Note:** 2026-12-09 17:49 UTC. The fixed half is verified: `playing_asks_for_no_memory` fails with the modulator targets cloned every block. Routing between tracks is still to do (#571).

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

### - [x] 21. The output waits on a lock shared with the input callback (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-08 15:20 UTC, on top of commit `394002a`. The input goes to the engine through a lock-free ring with one writer and one reader (`InputRing`, room made up front): the output never waits on the input callback, and the input callback asks for no memory. A frame that doesn't fit is dropped; the engine keeps the queue to `keep` frames as it reads.
- **Note:** 2026-12-09 06:57 UTC. The lock-free input ring that replaced the lock drops the newest frames when full, so input can come back seconds old: see #484.
- **Note:** 2026-12-09 17:49 UTC. Not verified by a test that fails without the fix: the lock was replaced by a new lock-free ring, and `frames_pass_between_threads_in_order` shows the ring's properties (in order, no memory asked for by the reader), but there is no old path left to take back. Needs a try-out (input and output running together without the output waiting).

`src/engine.rs:2548`: every chunk takes a blocking `lock()` on the sound-card input FIFO, which the
input callback also holds while it pushes a whole buffer and trims it (`:4756`–`:4764`). The input
callback can run on a lower-priority thread, so with an armed or monitored audio track the output
can miss its deadline (priority inversion).

**Fix:** a lock-free single-producer, single-consumer ring for the input; at least `try_lock`, and
count a busy lock as an input underrun.

### - [x] 205. Reopening the output at another sample rate drops MIDI out, chase and plug-in state (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. The rebuild keeps the MIDI outputs and their names and Chase MIDI Notes, and hands each hosted plug-in's state to its new instance. Not tried on a device that changes rate.
- **Fixed:** 2026-12-06 02:27 UTC, on top of commit `d1496dd`. With #460 and #470, the rebuild keeps MIDI out, chase, plug-in state and MIDI clock out, and ends the notes sent out.
- **Note:** 2026-12-07 00:59 UTC. The rebuild moved into `Rt::rebuild_at`; `a_new_output_rate_keeps_midi_out_and_the_groove` verifies MIDI out, its port names, Chase and MIDI clock out (and #346, #460, #470). Handing hosted plug-ins their state is still to be tried with a real plug-in.
- **Note:** 2026-12-09 17:49 UTC. Still to try with a real hosted plug-in at a rate change; MIDI out, Chase and MIDI clock out are covered by `a_new_output_rate_keeps_midi_out_and_the_groove`.

`src/engine.rs:4926`: `*rt = Rt::new(&song, sr)` keeps only the metronome, readout and input queue; `midi_out`, `out_ports`, `clock_ports` and `chase` are lost (the app sets the MIDI ones only at startup). `rt.song` is already the grooved copy, so the groove is applied twice, and hosted plug-ins go back to their last-saved state. Switching from a 44.1 kHz interface to 48 kHz headphones stops external synths and MIDI clock for the rest of the session.

**Fix:** rebuild from the UI's own Set (or `sync_song`) and carry over `midi_out`, `out_ports`, `clock_ports`, `chase` and the device instances, or have the UI apply them again after a reopen.

### - [x] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `open()` opens the input again when the output's rate changes.
- **Note:** 2026-12-09 17:49 UTC. Needs a try-out on a sound card whose rate changes while recording.

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [x] 338. Syncing the engine searches the old track list once per track, under the lock (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Each old track is looked for at its own place first (one list made per sync).
- **Note:** 2026-12-09 17:49 UTC. A speed-up no test can observe; needs a timing check or is left as read.

`src/engine.rs:2127`: `Rt::sync_with` searches `old_song.all_tracks()` linearly for each track, which grows with the square of the track count, and it runs under the engine lock on every sync, which is every frame of a knob drag. Example: a Set with hundreds of tracks does tracks² uid comparisons per frame while holding the audio lock.

**Fix:** try the same index first, or build a uid-to-index map once outside the per-track loop, ideally before the lock is taken, in `sync_song`.

### - [ ] 569. A muted or soloed-out chain in an instrument rack leaves notes hanging (#213 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/engine.rs:5355`: in `process_rack` a chain that is muted, or left out by another chain's Solo, is skipped with `continue`, so its note-offs never reach its instrument, and nothing calls `notes_off` when a chain is muted; the MIDI rack path (`apply_midi_rack`, line 5276) lets a muted chain's note-offs through on purpose. The key-zone filter (line 5373) drops note-offs outside the zone the same way, so a held note hangs if the zone is edited. Hold C3 on a pad synth in chain 2, mute chain 2, release C3, unmute: C3 still sounds until Stop, and the chain's `lag` line, not advanced, plays stale audio from before the mute.

**Fix:** For a skipped chain still deliver its note-offs (or call `notes_off` on its devices when it goes silent), and let note-offs pass the key-zone filter.

### - [ ] 570. A Hi-Quality effect hands its inner effect stale or zero sidechain channels (Low)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/oversample.rs:124`: the wrapper always passes all its prepared key channels (at least `WIDEST_BUS`) to the inner effect, however many the real key had, while `sidechain` updates only the channels the key supplied (`zip`). A mono key reaching an oversampled AutoFilter gets the wrapper's held zeros as a second channel, so an effect that averages its key channels reacts about 6 dB less in Hi-Quality than at normal quality.

**Fix:** Remember how many channels the key had in `sidechain` (`key_ch = key.len()`) and pass `&self.key2[..key_ch.min(kch)]` (line 135).

### - [ ] 571. Routing between tracks asks for memory on the audio thread every block (#20's fix doesn't cover it) (Medium)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/engine.rs:3295`: `post_stage` builds new vectors each block - `taps.insert(ti, ...to_vec())` for Audio From and `vec![vec![0.0; n]; 2]` for Audio To (line 3301); the parallel path builds `Vec::with_capacity(wave.len())` and `here` every wave (lines 3718-3719); and a sidechain source's first block runs `sc_bus.entry(..).or_insert_with` (line 3287). In a Set where a track takes Audio From another, each block allocates and frees several buffers in the audio callback; `playing_asks_for_no_memory` doesn't route between tracks, so it doesn't see this.

**Fix:** Keep these buffers in `Rt`, size them in `sync`, and refill them in place; add a routed Set to `playing_asks_for_no_memory`.

### - [ ] 572. Moving Track Delay, or a device's latency changing, reallocates delay lines on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/engine.rs:882`: `lag_block` does `*line = vec![vec![0.0; samples]; ch]` whenever the length changes, for Track Delay, Delay Compensation, the sidechain key wait (`run_keyed`) and rack chain lag, and `run_keyed` (line 5031) can allocate a new key buffer there too. Dragging Track Delay while playing at 96 kHz allocates and frees up to about 768 KB per change in the audio callback (#20's fix lists this as still allocating).

**Fix:** Give each line its full room when syncing (for example `2 * MAX_TRACK_DELAY_MS` worth) and change only the used length on the audio thread.

### - [ ] 573. A sidechain on an effect inside a rack chain is ignored (Medium)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/engine.rs:5419`: `process_rack` calls `dv.plugin.process` directly, never `run_keyed`/`run_effect` with a key, and has no `sc_bus` to pass; `BlockPlan::new` (`sc_wanted`, line 852) and `track_waves` (line 205) look only at a track's top-level devices. A compressor in a rack chain sidechained to the kick never ducks, and the kick's sound isn't even kept in `sc_bus` for it.

**Fix:** Collect sidechain sources from chain devices too and pass `sc_bus` into `process_rack`, or hide the sidechain option for devices inside a rack.

### - [ ] 574. After a device panics on a worker thread, its track's controller list is lost and grown again on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/engine.rs:306`: `DevJob::run` takes `tr.ctl` with `mem::take` and puts it back only when `run_devices` returns normally; in `run_guarded`'s panic branch `tr.ctl` stays empty, its room gone, so the next block's `ctl.extend(...)` (line 3694) allocates in the audio callback.

**Fix:** Restore `ctl` in a guard, or take and restore it in `run_guarded` around the `catch_unwind`.

### - [ ] 575. A panic in `all_notes_off` when an instrument is switched off isn't counted (Low)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/engine.rs:4648`: in `sync`, a panic in `all_notes_off` marks the device faulted but doesn't call `count_panic()`, unlike every other caught panic, so a plug-in instrument that panics when switched off stays faulted with no panic shown in the interface.

**Fix:** Call `count_panic()` in that branch.

### - [ ] 576. `Rng` seeded with 0 stays at 0 for good (Low)

- **Status:** Open
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)

`src/dsp_common.rs:10`: xorshift32 maps 0 to 0, so `Rng(0)` returns 0.0 forever and `bi()` returns -1.0 forever. No caller seeds it with 0 today, but the `library.rs` generators take the seed as a parameter: `noise_burst(..., 0)` would make a flat DC offset instead of noise.

**Fix:** Map a zero seed to a non-zero one in a constructor (`seed | 1`, or a fixed non-zero value).
