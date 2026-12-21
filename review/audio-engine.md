# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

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

### - [x] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `open()` opens the input again when the output's rate changes.
- **Note:** 2026-12-09 17:49 UTC. Needs a try-out on a sound card whose rate changes while recording.

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [x] 706. A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#571, #586 and #593 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.
- **Came back again:** 2026-12-20 22:55 UTC, commit `cad1cec2` (medium review of part 1, cycle 2): the review found the same allocation in `pdc_for` (now `src/engine.rs:3630`), including `pdc_compute` and `key.clone()` when a hosted plug-in's latency or the round trip changes without a sync. Still held back: not given to the builder.
- **Fixed:** 2026-12-21 21:13 UTC. On top of commit b7f1b048. The cause: the earlier fixes (#571, #586, #593) worked Delay Compensation out at the sync for edits, but when the key changed between syncs (a plug-in reporting a new latency, the round trip moving) the audio callback still worked the waits out itself, and every change built a uid map, collected the starts, wrapped a new Arc and freed the old one there. Now the callback never works them out (but in an export): it asks (pdc_want) and keeps the old waits; the screen works them out under the lock every frame it is asked (Rt::serve_pdc from Engine::keep_lag_room), ready wrapped; the callback takes them, finds each key track by walking the tracks (no map, nothing collected), and puts the waits replaced on a list with room made beforehand for the screen to let go of (pdc_retired)
- **To verify:** engine::lag_room_tests::a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread (a latency changing between syncs on a live engine, the blocks counted with alloc_count: fails without the fix, 11 allocations and 11 frees in the block that saw the change)

`src/engine.rs:3509`: When the compensation key changes (a device switched on or off, a plug-in changing its latency, the round trip moving), `pdc_for` builds a `HashMap` (`index`), collects `starts` into a `Vec`, may run `pdc_compute` (several Vecs) and makes a new `Arc<Pdc>`, dropping the old one inside the callback. Example: while playing, switch a look-ahead limiter on and off: each toggle allocates and frees a map, a Vec and an Arc in the callback.

**Fix:** Keep the uid-to-index map in `BlockPlan`, walk `song.tracks` and `song.returns` without collecting, and hand the old `Arc<Pdc>` back to the screen thread to drop; cover the path with an alloc-count test.

### - [x] 765. After a caught engine panic, Solo stops working until the next sync and every track is heard (#756's fix) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:35 UTC, commit `bcb24c04` (Cycle 3 medium review, part 1)
- **Fixed:** 2026-12-21 22:15 UTC. On top of commit 542aadad. The cause: #756/#757's fix worked Solo out at the sync and, for the block, took it out of the engine (mem::take) and put it back on the block's last line, so a panic caught by render_safely in between left no Solo until the next sync - every track heard. Now the engine holds Solo in an Arc that the sync (off the audio thread) replaces, and the block reads it through a second handle (a count: nothing asked for or freed) instead of taking it out, so nothing is lost when a block ends early
- **To verify:** engine::solo_after_panic_tests::solo_holds_after_a_panic_in_a_block (two tracks at steady levels, one soloed, a block panicking partway after taking its state - a test hook, as a bug in the engine would - then the next block's level: fails without the fix, 0.75 against 0.25, both tracks heard)

`src/engine.rs:3801`: `render_chunk` takes `self.solo` out with `mem::take` and puts it back only on its last line (4678); this came with #756/#757's fix (`fe8a1fa8`). A panic in between is caught by `render_safely`, so `self.solo` stays `None`: on every later block `SoloOut::of` returns not-off for every track and the whole mix plays until an edit makes a sync.
- **Held back:** 2026-12-21 UTC. It came in with a fix (#756/#757's, `fe8a1fa8`), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Restore it in a drop guard, or read `self.solo` by reference in `render_chunk`; in `render_safely`'s panic path also put back the per-block state taken out. Test: a panic partway through a block with a track soloed; the next block still plays only the soloed track.
