# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(76).md`](../ISSUES(76).md).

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

### - [x] 338. Syncing the engine searches the old track list once per track, under the lock (Low)

- **Status:** Fixed in part, see #699
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Each old track is looked for at its own place first (one list made per sync).
- **Note:** 2026-12-09 17:49 UTC. A speed-up no test can observe; needs a timing check or is left as read.
- **Re-checked:** 2026-12-17 22:58 UTC. The per-track search is fixed (`src/engine.rs:2700`), but dropping removed tracks still searches a list once per track: #699.

`src/engine.rs:2127`: `Rt::sync_with` searches `old_song.all_tracks()` linearly for each track, which grows with the square of the track count, and it runs under the engine lock on every sync, which is every frame of a knob drag. Example: a Set with hundreds of tracks does tracks² uid comparisons per frame while holding the audio lock.

**Fix:** try the same index first, or build a uid-to-index map once outside the per-track loop, ideally before the lock is taken, in `sync_song`.

### - [x] 699. Syncing the engine still compares every track with every other when it drops removed tracks (#338's fix doesn't cover it) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 22:58 UTC, commit `81db5c7` (check by hand of the findings not yet verified)
- **Fixed:** 2026-12-20 17:18 UTC, on top of commit 8d680880. Rt::sync_with drops removed tracks through keep_only: the live ids sorted once and binary-searched, not scanned once per track
- **To verify:** engine::keep_only_tests::dropping_removed_tracks_compares_little (counts comparisons: 1,500,500 for 2,000 tracks with the old scan, under 100,000 now)

`src/engine.rs:2759`: `self.tracks.retain(|k, _| alive.contains(k))`, where `alive` (`src/engine.rs:2681`) is a `Vec` of every track's id, so each sync makes tracks × tracks comparisons under the engine lock, on every frame of a knob drag: the growth #338 removed from the per-track search. Example: a Set with 300 tracks makes about 90,000 comparisons per sync.

**Fix:** keep `alive` as a set (or sort it and use `binary_search`), made outside the lock or kept between syncs so the audio side asks for no memory.

### - [ ] 706. A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#571, #586 and #593 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/engine.rs:3509`: When the compensation key changes (a device switched on or off, a plug-in changing its latency, the round trip moving), `pdc_for` builds a `HashMap` (`index`), collects `starts` into a `Vec`, may run `pdc_compute` (several Vecs) and makes a new `Arc<Pdc>`, dropping the old one inside the callback. Example: while playing, switch a look-ahead limiter on and off: each toggle allocates and frees a map, a Vec and an Arc in the callback.

**Fix:** Keep the uid-to-index map in `BlockPlan`, walk `song.tracks` and `song.returns` without collecting, and hand the old `Arc<Pdc>` back to the screen thread to drop; cover the path with an alloc-count test.
