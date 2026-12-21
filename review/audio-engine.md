# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(74).md`](../ISSUES(74).md).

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

### - [x] 735. Changing the thread count during playback rebuilds the routing plan and Delay Compensation in the audio callback (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 22:55 UTC, commit `cad1cec2` (medium review of part 1, cycle 2, files as they stand)
- **Fixed:** 2026-12-20 23:41 UTC, on top of commit 698c9e76. One thread-count expression for the plan (Rt::plan_threads, with the par::inside check) in sync_with and render_chunk; when the count changes during live playback, render_chunk keeps the plan in use and raises Readout::plan_want, and Engine::keep_pool (the screen's thread, every frame) makes the new plan and its Delay Compensation through Rt::plan_for, the step sync_with uses; a pool asked for meanwhile follows the new plan's count. Offline renders still plan in place
- **To verify:** engine::pool_twice_tests::a_new_thread_count_is_planned_off_the_audio_thread (fails with the plan rebuilt in render_chunk: the callback's plan has the new count)
- **Note:** 2026-12-21, builder. The #735 commit (`c1766ad3`) dropped the Set's tuning (`set_tuning_table`) from `sync_with` when the plan moved into `plan_for`: a Set's tuning no longer reached the instruments. Put back in the next commit, with `engine::track_delay_tests::a_sync_puts_the_sets_tuning_in_force` (fails without the call).

`src/engine.rs:3811`: `render_chunk` calls `BlockPlan::new` (`routing_plan`, `track_waves`, a HashSet) whenever `b.threads != threads`, and the new plan's id makes `pdc_for` recompute Delay Compensation there too. `sync_with` (line 2975) works out `threads` without the `!crate::par::inside()` check line 3807 uses, so inside `par::map` with `threads_here > 0` every sync builds a plan that `render_chunk` throws away and rebuilds, with the `pdc_pending` sync prepared. Example: Settings > Audio > Performance > Threads from Auto to 4 while a 100-track Set plays: the next block plans and compensates in the callback and drops out; stem renders that set threads_here pay for a second plan after every sync.

**Fix:** Use one thread-count expression in both places; when the count changes, ask the screen thread for a new plan (as `pool_want` does) and keep the old plan until it arrives.

### - [x] 736. A drum kit's return chains lose their Delay Compensation line on every sync, so editing anything makes them stutter (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 22:55 UTC, commit `cad1cec2` (medium review of part 1, cycle 2, files as they stand)
- **Fixed:** 2026-12-20 23:46 UTC, on top of commit c1766ad3. sync_devices_from takes each old kit return chain's Delay Compensation line (lag, lag_pos) before rebuilding the returns and puts it back by place, as it does for the rack and kit chains
- **To verify:** engine::kit_return_tests::a_sync_keeps_a_kit_returns_line (fails without the hand-over: the line is empty after a sync)

`src/engine.rs:5424`: `sync_devices_from` rebuilds `dr.returns` through `chain_rt`, which starts with `lag: vec![]` and `lag_pos: 0` and never carries the old lines over (rack chains do, through the `lags` hand-over above). `kit_with_pad_fx`'s `lag_block(&mut rc.lag, .., slow_rets - mine, ..)` then sees a length mismatch and restarts the line silent, so the return drops `slow_rets - mine` samples of output after every sync. Example: a kit with a 1024-sample spectral effect on one return and a plain reverb on another; while a knob is dragged (a sync per frame) the reverb return loses about 21 ms per frame: crackling for as long as anything is edited.

**Fix:** Take each old return's `(lag, lag_pos)` before rebuilding and put them back, as is done for `dr.chains`; a test that a sync keeps a kit return's line.

### - [x] 756. Soloing a track inside a group silences it, and soloing a group silences the tracks inside (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 00:00 UTC, commit `680f8bab` (medium review of part 6a, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:00 UTC, on top of commit bc37e8e8. One rule for who is heard under Solo, Song::solo_heard: a soloed track plays with everything its sound goes through (its groups, the tracks its Audio To leads to, followed along) and, for a group, the tracks inside it. The engine works it out at each sync (Rt::solo) and mix_out turns off only the outputs it leaves out; the mixer's dimming follows the same rule (worked out once per frame)
- **To verify:** engine::solo_tests::solo_in_a_group_is_heard_through_it (fails with the old rule, only the soloed track heard: soloing the track in the group gives silence)

`src/engine.rs:4672`: The Solo buttons (mixer, session.rs:2366; Arrangement header, arrange.rs:2647; the S key, actions.rs:141) set only the pressed track's `solo`, and the engine (`muted = t.mute || (any_solo && !t.solo && kind != Return)`) mutes every unsoloed track, including the group the soloed track plays through (route_in) and the members feeding a soloed group; the same for a track whose Audio To points at another track. `stem_song` (engine.rs:6990) already counts ancestors and members as heard; live playback doesn't. Example: group G holds A and B; Solo A: G is muted, so nothing is heard; Solo G: A and B are muted, so nothing is heard either.

**Fix:** In the engine, count a track as soloed when it, one of its groups or one of the tracks feeding it is soloed (as stem_song does), and match the mixer's implied-mute dimming (session.rs:2318); a test for both cases.
