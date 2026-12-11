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

### - [x] 574. After a device panics on a worker thread, its track's controller list is lost and grown again on the audio thread (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 17:38 UTC, commit `4b9411e` (second medium review of part 1, the audio engine)
- **Fixed:** 2026-12-11 09:30 UTC, on top of commit `205bd84`. The worker job takes the track's controller list out around the devices' run and always puts it back, after a panic too.

`src/engine.rs:306`: `DevJob::run` takes `tr.ctl` with `mem::take` and puts it back only when `run_devices` returns normally; in `run_guarded`'s panic branch `tr.ctl` stays empty, its room gone, so the next block's `ctl.extend(...)` (line 3694) allocates in the audio callback.

**Fix:** Restore `ctl` in a guard, or take and restore it in `run_guarded` around the `catch_unwind`.

**To verify:** 2026-12-11: not reachable by a test as the code stands: `run_devices` catches every device panic itself, so `run_guarded`'s panic branch (the path this fix covers) is only a backstop. Verify by reading in a review, or with a test hook that panics outside `run_devices`.

### - [ ] 577. A muted rack chain leaves a Chord effect's added notes hanging (#569's fix doesn't cover it) (Medium)

- **Status:** Open
- **Found:** 2026-12-11 04:59 UTC, commit `b66a0fa` (medium review of the #569–576 fixes on `main`)
- **Fixed:**

`src/engine.rs:1593`: `chain_note_offs` passes note-offs through timed MIDI effects and nested racks only, not through plain MIDI effects (`midi_fx_apply`), so a Chord effect never turns one note-off into one per chord tone.

Instrument rack chain: Chord (+4, +7) → synth. Hold C4 (C4, E4, G4 sound with one id), mute the chain, let go: one note-off reaches the synth and `deliver_notes` ends one tone; E4 and G4 stay in `sounding` and hang when the chain is unmuted.

**Fix:** In `chain_note_offs`, pass the note-offs through `midi_fx_apply` for MIDI effects that are on and not timed, as the unmuted path does.

### - [ ] 578. Lifting the sustain pedal while a rack chain is muted doesn't reach its instrument (#569's fix doesn't cover it) (Low)

- **Status:** Open
- **Found:** 2026-12-11 04:59 UTC, commit `b66a0fa` (medium review of the #569–576 fixes on `main`)
- **Fixed:**

`src/engine.rs:1608`: `chain_note_offs` calls `deliver` only when there are note-offs (`!evs.is_empty()`), and `deliver` is also what sends the block's controller messages, so a pedal-up in a block with no note-off is never sent.

Pedal down, play C4 into a chain, mute the chain, let go of C4 (sustained), lift the pedal in a later block: the pedal-up is dropped and C4 is still held when the chain is unmuted.

**Fix:** Call `deliver` when `!evs.is_empty() || !ctl.is_empty()`.

### - [ ] 579. An effect in a rack chain gets its sidechain key without Delay Compensation (#573's fix doesn't cover it) (Low)

- **Status:** Open
- **Found:** 2026-12-11 04:59 UTC, commit `b66a0fa` (medium review of the #569–576 fixes on `main`)
- **Fixed:**

`src/engine.rs:5600`: the new chain path calls `dv.plugin.sidechain(k, n)` on the raw `sc_bus` buffer; top-level devices go through `run_keyed`, which delays the key by `sc_lag`, but `sc_lag` is worked out only for `tr.devs` (around line 3197).

A track with a look-ahead limiter, then a rack whose chain holds a compressor keyed by the kick track: the key arrives early by the latency, so the ducking leads the kick.

**Fix:** Work out `sc_lag` for devices in chains too (from the chain latencies) and run chain devices through `run_keyed`.

### - [ ] 580. Changing Track Delay can still ask for memory on the audio thread (#572's fix doesn't cover it) (Low)

- **Status:** Open
- **Found:** 2026-12-11 04:59 UTC, commit `b66a0fa` (medium review of the #569–576 fixes on `main`)
- **Fixed:**

`src/engine.rs:2653`: the sync reserves delay-line room only for `song.tracks` with `delay_ms != 0`, up to `2*MAX + CHUNK`. Returns use `track_delay` too (line 3946) but get none; a track at 0 ms is delayed when another track has a negative delay; `pdc.wait` and `pdc.ret` can exceed the `CHUNK` headroom; `tline`, `pline` and rack `ch.lag` lines get no reserve.

Track 1 at 0 ms with an empty line; set track 2 to -20 ms: track 1's `delay_samples` becomes 960 and `lag_block` grows its line on the audio thread. The same for a return with Track Delay, or a plug-in's latency pushing `pdc.wait` past `CHUNK`.

**Fix:** Reserve for every track and return whose lag can be non-zero, sized 2*MAX plus the largest PDC wait, and reserve `tline`, `pline` and the rack `ch.lag` lines too.

### - [ ] 581. A delay line going from one channel to two can panic on the audio thread (from #572's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-11 04:59 UTC, commit `b66a0fa` (medium review of the #569–576 fixes on `main`)
- **Fixed:**

`src/engine.rs:908`: when `line.len() != ch`, `lag_block` pads with empty `Vec`s but checks only `line.first()`'s length; if the first channel already has `samples` entries, the new second channel stays empty and `line[1][p]` is out of bounds. The old code rebuilt every channel when the count changed.

A line last used with a one-channel buffer (`line = [[..; samples]]`), then a two-channel buffer: `resize_with` adds an empty channel, the first's length matches, and the swap loop panics on the audio thread (caught: the track goes silent for the block and counts a panic).

**Fix:** Reset every channel when the channel count changes, or check every channel's length.
