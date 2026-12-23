# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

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

### - [x] 970. Deleting a device can stall the audio while its plug-in shuts down under the engine lock (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-23 15:50 UTC. Devices a sync finds the new Set no longer uses (left over in a track's chain, in a rack's or kit's chains, or on a deleted track) are put aside in a thread-local list (`LET_GO`, beside `PREPARED`) instead of being dropped under the engine's lock, and `let_go_now` drops them once it is released: in `sync_song_counted` after its lock, in `Rt::sync` and the stress run's syncs (src/engine.rs, src/stress.rs).
- **To verify:** `engine::routing_engine_tests::removed_devices_are_let_go_after_the_lock` (a device taken out and a track deleted: under the lock both are put aside, not dropped, and `sync_song` leaves none behind; checked to fail when they are dropped at once).

`src/engine.rs:3075`: In `sync_with`, under the engine lock, `sync_devices(std::mem::take(&mut tr.devs), ...)` drops every old device the new Set no longer uses when it returns; a hosted plug-in's destructor and editor close run while the audio callback waits on `rt.lock()`. Only unused PREPARED devices are let go after the lock.

**Fix:** Return the unused `DevRt`s from `sync_with` (as it returns the old Song) and drop them after the lock is released. Test: a device whose Drop records whether the engine lock is held is dropped outside it.
