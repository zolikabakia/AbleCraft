# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(90).md`](../ISSUES(90).md).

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

### - [ ] 706. A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#571, #586 and #593 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.
- **Came back again:** 2026-12-20 22:55 UTC, commit `cad1cec2` (medium review of part 1, cycle 2): the review found the same allocation in `pdc_for` (now `src/engine.rs:3630`), including `pdc_compute` and `key.clone()` when a hosted plug-in's latency or the round trip changes without a sync. Still held back: not given to the builder.

`src/engine.rs:3509`: When the compensation key changes (a device switched on or off, a plug-in changing its latency, the round trip moving), `pdc_for` builds a `HashMap` (`index`), collects `starts` into a `Vec`, may run `pdc_compute` (several Vecs) and makes a new `Arc<Pdc>`, dropping the old one inside the callback. Example: while playing, switch a look-ahead limiter on and off: each toggle allocates and frees a map, a Vec and an Arc in the callback.

**Fix:** Keep the uid-to-index map in `BlockPlan`, walk `song.tracks` and `song.returns` without collecting, and hand the old `Arc<Pdc>` back to the screen thread to drop; cover the path with an alloc-count test.

### - [x] 761. Stems of a Set with a tempo lane come out at the fixed Set tempo, out of step with the arrangement (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:35 UTC, commit `bcb24c04` (Cycle 3 medium review, part 1)
- **Fixed:** 2026-12-21 03:53 UTC, on top of commit e5e6496e. engine::stem_song clears only Main's volume and pan lanes and keeps its tempo lane, as render_track does, so every stem plays at the tempos the arrangement does
- **To verify:** engine::tempo_lane_render_tests::a_stem_follows_the_tempo_lane (exports the mix and a stem through stem_song and export_by: fails without the fix, the stem 4 s against the mix's 8 s)

`src/engine.rs:7123`: `stem_song` calls `s.master.auto.clear()`, which also removes the Tempo lane kept in Main's automation; `render_track` keeps that lane on purpose (#208). A Set whose tempo ramps from 120 to 140 BPM exports stems that each play at the constant `song.tempo`, so they land at other times than the full mix export and drift apart when laid back together.

**Fix:** Clear only Main's volume and pan lanes, as `render_track` does: `s.master.auto.retain(|l| l.target == AutoTarget::Tempo)`. Test: stems of a Set with a tempo ramp line up with the master export.

### - [x] 762. With Delay Compensation on, a sidechained effect on the Main track gets its key too early (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:35 UTC, commit `bcb24c04` (Cycle 3 medium review, part 1)
- **Fixed:** 2026-12-21 04:02 UTC, on top of commit 96b85133. pdc_for's sidechain-lag pass also visits Main's devices, starting from when Main's sum is ready (ret_ready + before_returns), so a keyed effect on Main waits for its key as long as the mix is held up
- **To verify:** engine::routing_engine_tests::a_keyed_effect_on_main_waits_for_its_key (a look-ahead limiter on a track, a keyed compressor on Main; renders through Rt: fails without the fix, lag 0)

`src/engine.rs:3656`: `pdc_for` sets `sc_lag` only for devices on tracks (the `starts` iterator); Main's `TrackRt` is never visited, so its devices keep `sc_lag = 0`. With a look-ahead limiter (latency L) on a track feeding Main and a compressor on Main keyed by a kick track with no latency, Main's input comes `top` samples late but the key arrives undelayed, so the ducking starts `top` samples before the kick.

**Fix:** Add `(song.master.uid, p.ret_ready + p.before_returns)`, the moment Main's sum is ready, to `starts`. Test: a keyed compressor on Main gets the key delayed by the plan's top latency.

### - [x] 763. A sidechained effect in a rack chain after an External Audio Effect gets its key late by the round trip; one in a kit's return chain gets no lag at all (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:35 UTC, commit `bcb24c04` (Cycle 3 medium review, part 1)
- **Fixed:** 2026-12-21 04:02 UTC, on top of commit 96b85133, with #762. Inside a rack chain the lag pass counts each device's hold-up as the chains do (inner_latency: an External Audio Effect's round trip and latency setting aren't in it), and it visits a kit's return chains too
- **To verify:** engine::routing_engine_tests::keyed_effects_in_chains_and_kit_returns_get_their_lag (renders through Rt: fails without the fix, the compressor after an External Audio Effect lagging 624 samples instead of 144, and the kit return's lag 0)

`src/engine.rs:3669`: `lags` recurses into `d.chains` and advances `at` with `dev_latency(d, sr, trip)`, which inside a chain adds the sound card's round trip that `chain_inner_latency` and `inner_latency` count as 0 (#596); it never visits `d.returns`. A chain [ext_fx, compressor keyed by track K] with a 512-sample round trip delays the key 512 samples too many (about 10 ms of late ducking); a keyed compressor in a kit return keeps whatever `sc_lag` it had.

**Fix:** Inside chains advance `at` with `inner_latency(d, sr)`, and recurse into `d.returns` too. Test: a keyed effect after ext_fx in a chain gets the same lag as without it; one in a kit return gets its lag.

### - [x] 764. A rack chain with a plug-in that can't load makes the rack's macros move the wrong devices (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 03:35 UTC, commit `bcb24c04` (Cycle 3 medium review, part 1)
- **Fixed:** 2026-12-21 04:09 UTC, on top of commit a32d076d. When a rack syncs, each macro map is pointed at its device's place in the running chain, found by the device's id (a device that can't load here is left out of the running chain); a map to a device that didn't load moves nothing
- **To verify:** engine::routing_engine_tests::a_macro_moves_its_device_after_one_that_cant_load (renders the rack through Rt: fails without the fix, the Auto Filter not moved)

`src/engine.rs:6109`: `sync_devices_from` skips a device whose `fx::create` returns None (line 5288), so a chain's runtime `devs` is shorter than the model's, while `process_rack` still indexes it with the model's position (`c.devs.get_mut(m.dev)`). In a chain [VST synth not installed here, Auto Filter, Reverb] with Macro 1 on Reverb's Dry/Wet (dev 2), `get_mut(2)` finds nothing, and a map to dev 1 drives Reverb instead of Auto Filter, possibly on a parameter index that means something else there.

**Fix:** Find the mapped device by uid (keep the uid in the macro map), or keep a silent placeholder `DevRt` for a device that failed to load so the indexes stay in step. Test: a chain with an unloadable plug-in first; a macro still moves the device it was mapped to.

### - [ ] 765. After a caught engine panic, Solo stops working until the next sync and every track is heard (#756's fix) (Low)

- **Status:** Open
- **Found:** 2026-12-21 03:35 UTC, commit `bcb24c04` (Cycle 3 medium review, part 1)

`src/engine.rs:3801`: `render_chunk` takes `self.solo` out with `mem::take` and puts it back only on its last line (4678); this came with #756/#757's fix (`fe8a1fa8`). A panic in between is caught by `render_safely`, so `self.solo` stays `None`: on every later block `SoloOut::of` returns not-off for every track and the whole mix plays until an edit makes a sync.
- **Held back:** 2026-12-21 UTC. It came in with a fix (#756/#757's, `fe8a1fa8`), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Restore it in a drop guard, or read `self.solo` by reference in `render_chunk`; in `render_safely`'s panic path also put back the per-block state taken out. Test: a panic partway through a block with a track soloed; the next block still plays only the soloed track.
