# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(89).md`](../ISSUES(89).md).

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


### - [ ] 592. Some delay lines are still made or grown on the audio thread when a latency changes (#572 and #586 again) (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:4234`: when the click's lag changes, `self.cline = vec![0.0; click_lag]` drops the room `reserve_lag_room` set aside and allocates a new line on the audio thread; `mix_out` does the same for each track's send line (`tr.sline = vec![[0.0; 4]; send_lag]`, `:4390`). `reserve_lag_room` (`:2766`) never reserves the cue line `qline`, the six `sur_lag` lines or `sline`, so `lag_block` grows them inside the callback. Example: while playing, switching on a look-ahead limiter or a hosted plug-in with latency changes `pdc.total` and `pdc.send`; the next callback reallocates and frees the click, send, cue and surround lines, which can drop out on a heavy Set.

**Fix:** resize `cline` and `sline` within their reserved room (`clear()` then `resize`), and reserve `qline`, the `sur_lag` lines and every track's `sline` in `reserve_lag_room`; extend `moving_track_delay_asks_for_no_memory` to a latency change with sends, the cue and surround on.

### - [ ] 593. Every Set hand-over rebuilds the routing plan and Delay Compensation on the audio thread (#20's fix doesn't cover it) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:2742`: `sync_with` sets `self.block_plan = None`, so the next `render_chunk` calls `BlockPlan::new` (`:3515`: `routing_plan`, `track_waves` with its Vecs, a HashSet). The new plan's id changes the PDC key, so `pdc_for` runs `pdc_compute` (about 10 Vecs), builds its `index` HashMap, collects the starts and makes a new Arc (`:3313`-`:3353`), all inside the callback. Dragging a knob hands the Set over every frame (about 60 times a second), so a big Set gets dozens of allocations per callback while knobs move. `playing_asks_for_no_memory` plays without syncing, so it doesn't see this.

**Fix:** build the BlockPlan (and the Pdc where possible) in `sync_with`, on the screen's thread, and hand the audio thread the finished value; add a sync to the no-memory test.

### - [ ] 594. MIDI sent between tracks asks for memory on the audio thread every block (#571's fix doesn't cover it) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:3525` and `:3938`: `render_chunk` makes a new `HashMap<usize, Vec<Ev>>` each block, and `midi_in.entry(j).or_default().extend(...)` allocates the map and a fresh Vec for each target track in every block that carries notes; both are freed at the end of the block. Example: track A uses MIDI To track B and plays an arpeggio; every block with notes allocates and frees on the realtime thread.

**Fix:** keep a per-track `Vec<Ev>` with room in `Rt`, like `route_in`/`route_in_on`, and clear it each block; add MIDI To to the routed Set in `playing_asks_for_no_memory`.

### - [ ] 595. Turning a send back up plays old audio into the return first (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:4468`: the send delay line `tr.sline` only advances inside `if sends_on`. While every send is at 0 it keeps the last `send_lag` frames from when the sends were last on, and raising a send later lets those frames into the return first. Example: Delay Compensation gives a track a send lag of 2000 samples; the reverb send sits at 0 for a minute and is raised; the first 2000 samples sent are audio from a minute ago, heard as a ghost fragment in the reverb.

**Fix:** advance (or clear) the line while the sends are off, or zero `sline` when the sends go from off to on.

### - [ ] 596. An External Audio Effect or External Instrument in a rack chain does nothing, but Delay Compensation still counts its round trip (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:969`: `dev_latency` for a rack passes `round_trip` into its chains, so the rack reports the round trip plus Hardware Latency. But `process_rack` only calls the stub's `process` (the device is a `Modulator` stub, `src/fx.rs:1442`); only top-level devices get the hardware send and return (`:5319`, and `:3918` for notes), and `process_rack` lines up its own chains with a round trip of 0 (`:5701`). Example: an External Audio Effect in an Audio Effect Rack chain with a measured round trip of 600 samples sends nothing to the hardware, yet every other track is delayed by 600+ samples, so the rack's track plays early against the mix.

**Fix:** support the external devices inside rack chains, or have them report 0 latency there (pass 0 into chains) and refuse them in racks.

### - [ ] 597. Resetting a Hi-Quality effect asks for memory on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/oversample.rs:221`: `Oversampled::reset` replaces every lane with `*l = Lane::new()`, allocating two Vecs per channel (6 or more channels) and freeing the old ones. The engine calls `reset()` on the audio thread from `not_a_number_out` (`src/engine.rs:5504`) whenever an output sample is NaN or infinite. Example: a Hi-Quality distortion fed a NaN gives a non-finite sample, and the reset inside the callback makes about a dozen allocations and frees.

**Fix:** zero the existing `up`/`down` buffers in place (`fill(0.0)`) instead of building new lanes.

### - [ ] 598. A panic in the engine's own code in the output callback ends the whole program (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:6354`: only device code is wrapped in `catch_unwind` (`run_devices`, `run_effect`, ...). `s.render(frames)` and the rest of `render_chunk` (indexing such as `self.sur_buf[c][i]` or `plan.audio_from[ti]`, and `lag_block`) run unguarded in the cpal callback, where a panic unwinding into the native audio callback aborts the program. Example: a routing plan out of step with the Set (`audio_from` shorter than the track list after an edit) panics on an index, and the app aborts with unsaved work lost instead of losing one block.

**Fix:** wrap `render` and `publish` in `catch_unwind` and write silence for that callback when it fails (and report it, as device panics are).

### - [ ] 599. A looping session clip rendered in a Set with a tempo lane comes out the wrong length (#208's fix doesn't reach it) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:6707`: `render_track` keeps the Set's tempo lane (`:6670`), so the clip, placed at beat 0, renders at the lane's tempo, but `render_session_clip` cuts and folds the loop at `frames = len * 60 / s.tempo * sr`, using the Set's fixed tempo. Example: Set tempo 120 with a tempo lane of 90 at the start; freezing or bouncing a 4-beat looping session clip renders about 2.67 s but cuts and folds at 2.0 s, so the loop is short, its tail folds onto the wrong place, and it clicks or drifts when looped.

**Fix:** size it with `crate::model::secs_between(&s, 0.0, len) * sr`, or remove the tempo lane for session-clip renders (session clips don't follow the arrangement); add a case to `renders_follow_the_tempo_lane`.

### - [ ] 600. A follow action can jump to a deactivated clip, which then plays silence (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)

`src/engine.rs:2444`: `follow_slot` counts every filled slot (`c.as_ref().map(|_| i)`) without checking `active`, while `launch`, scene launches and `launch_row` all skip deactivated clips. It also collects two Vecs on the audio thread each time a follow action fires. Example: a track has clips in slots 0-2 with slot 1 deactivated, and slot 0's follow action is Next; when slot 0 ends, slot 1 launches and the track is silent for its length instead of moving on to slot 2.

**Fix:** filter the slots on `c.active`, and pick the target without collecting (count first, then `nth`).
