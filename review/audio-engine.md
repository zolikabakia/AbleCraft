# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 822. A recording longer than about 4 minutes still grows the take's chunk list on the audio thread (#18 again) (Medium)
- **Status:** Validation 2026-12-23: `a_long_recording_asks_for_no_memory_in_render` passes on Windows and macOS but fails on Linux CI (ubuntu-22.04 and 24.04) at `534684f6`: render makes 3000 allocations and 3000 frees in the first recorded second. The Linux recording path still asks for memory on the audio thread; find it there (run the test under Linux or WSL) and fix it in the shared path. Found 2026-12-23 (reproduced in WSL with gdb): `perf::auto_threads()` calls `std::thread::available_parallelism()` in every block, which on Linux reads the cgroup files and allocates; see review/solutions.md.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 13:25 UTC, commit `8b5b37d3` (Cycle 5 medium review, part 1)
- **Fixed:** 2026-12-23 02:28 UTC. The take-list part (7b9c6fc8) stands; the Linux cause, as review/solutions.md: the audio thread asked the system for its core count every block when Threads is Automatic (`perf::auto_threads` -> `available_parallelism()`, which reads the cgroup files and allocates on Linux). Now one rule in `engine::perf`: the cores are looked up once off the audio thread (`perf::init`, called in `main` and `Rt::build`) into an atomic, and `auto_threads` only reads it (2 before it is known). The screen, the benchmark, the stress check and a test use `perf::cores()` instead of asking themselves. The no-memory tests keep `threads_here = 1` (how blocks are shared out differs per machine, as their comments say); the new test covers the default path.
- **To verify:** `engine::perf_tests::render_never_asks_how_many_cores` (Threads on Automatic, a second rendered: the lookup counter doesn't move and `perf::threads` asks for no memory; 752 lookups with a lookup per block), and `engine::take_chunk_tests::a_long_recording_asks_for_no_memory_in_render` on Linux CI.

`src/engine.rs:1328`: `Take::push2` pushes each chunk onto `self.chunks`, made with room for 256 (`Vec::with_capacity(256)`, line 4271). After 256 chunks (about 4.3 minutes at 48 kHz, 2.1 at 96 kHz) that Vec reallocates and copies in the audio callback, and again at every doubling. The first `self.takes.entry(..).or_insert_with(..)` also allocates in the callback when a take starts. #18's fix made the chunks themselves ahead of time, not the list that holds them.

**Fix:** Reserve the take's chunk list and its map entry on the screen's side (for example in `keep_take_room`, next to the spare chunks), or keep the chunks in a fixed, preallocated structure; test with the allocation counter over a take of more than 256 chunks.

### - [x] 843. Chord and Scale's record of held keys is never cleared, so the #824 fix wears out and can end the wrong notes (came in with #824's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 02:44 UTC. As review/solutions.md: `MidiFxState::forget_notes` is the one reset and now clears `became`; `DevRt::notes_off` calls it for every device (Stop, a cut clip); `let_go` also runs `let_go_became` (note-offs at the block's start for every tone a held key became, the record emptied), and the track's chain calls `let_go` for every switched-off device, as does `chain_note_offs` for a switched-off plain MIDI effect; `keep_became` replaces a record of the same key and id, and when full the oldest makes way (`take_became` keeps the order) - no memory asked for (src/engine.rs). One difference in the test: switched off with the key still held, the key's own note sounds on until its note-off (the tones share its id).
- **To verify:** `engine::midi_rack_tests::chord_forgets_held_keys_at_stop_and_switch_off` (a key held over a Stop leaves no record and the later chord ends whole; 200 Stops leave the record empty; switching the Chord off while held ends its added tones and the key's note-off the rest; the old code kept the record).

`src/engine.rs:147`: `MidiFxState::became` loses an entry only on that key's note-off. Stop clears `tr.held`/`tr.live_held` (no note-offs), `forget_notes`/`notes_off` reset only timed effects, and a switched-off Chord never sees note-offs. Stale entries pile up to the 128 kept, after which nothing is recorded. A clip note keeps its id (`clip_note_id`), so after Stop and a chord change its note-off takes the stale entry and the new chord's extra tone hangs.

**Fix:** Clear `became` in `DevRt::notes_off`/`forget_notes` for midi_chord/midi_scale and when the device is switched off. Test: play through Chord, Stop mid-chord, change the chord, play and release: nothing hangs; 200 stops leave the record empty.

### - [x] 908. Exports, freezes and bounces hard-clip at 0 dBFS, even as 32-bit float or with Normalize (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 03:42 UTC. As the Fix line, by engine kind rather than in the callback: Main, the cue mix and the 5.1 channels are held to -1..1 only in a live engine, on the way to the sound card; an offline engine (exports, freezes, bounces, Consolidate - `Rt::new_offline`) keeps what is past 0 dB, for a float file or Normalize. Integer files are still held to full scale as craft-audio writes them (src/engine.rs). The sound played live is unchanged.
- **To verify:** `engine::routing_engine_tests::an_offline_render_keeps_what_is_past_0_db` (a track peaking at +6 dB: `render_track` keeps peaks above 1.5 - the old code gave exactly 1 - while a live render stays at or under 1.0).

`src/engine.rs:4823`: `render_chunk` clamps Main (and the 5.1 channels) to -1..1 every block, and `render_until`/`take_rendered`/`render_track` save that clamped `rt.out`. A track peaking at +6 dB played with its fader at -10 dB is clean live, but Freeze renders it at 0 dB and the float WAV is flat-topped; a float export with Normalize is clipped first, then scaled.

**Fix:** Clamp only on the way to the sound card (in the output callback), not in the engine's master buffer that offline renders read. Test: a render of a +6 dB sine to float keeps peaks above 1.0; the live callback path still clamps.

### - [x] 909. The audio callback allocates and frees when 5.1 is switched, a buffer grows, a sidechain is removed or a keyed effect first runs (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 03:50 UTC. As the Fix line, checked against the code: `sync_with` gives the output buffers (`out`, `cue_out`, `ext_out`) room for the largest callback block likely (8,192 frames, or more if one was seen) and `out6` its room when Main Out is 5.1; `render` only marks `out6` unused when 5.1 is off (its room kept); a sidechain no device listens to lets its buffer go in `sync_with`, no longer in the audio callback (src/engine.rs). The keyed effect's key buffer was already made at sync (`dr.work`), so `lagged_key`'s fallback isn't reached and is left as it is.
- **To verify:** `engine::routing_engine_tests::render_asks_for_no_memory_across_layout_changes` (the first render after each change asks for and frees no memory: the keyed effect running, 5.1 on, off and on again, a 4,096-frame block, the sidechain taken away; the old code asked for memory at '5.1 on' and at the bigger block).

`src/engine.rs:3645, 4019, 5918`: `render` grows `out6` to frames*6 when Main Out 5.1 turns on and frees it when it turns off; `out`/`cue_out`/`ext_out` grow with a bigger callback buffer; `sc_bus.retain` frees a removed sidechain's buffers on the audio thread; `lagged_key` builds a new `vec!` the first time a keyed effect runs.

**Fix:** Size these buffers on the screen's side (`sync_with`, or when the stream opens), keep `out6` and only mark it unused, drop `sc_bus` entries in `sync_with`, pre-size the lagged key. Test with `alloc_count::count` around render across each change.

### - [x] 910. The sample position given to devices jumps when tempo, Tempo Nudge or Network Sync trim changes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 03:59 UTC. As the Fix line, with the reset by jump: the engine keeps the transport's place in samples and seconds and counts it on by the block's frames while playing; it is worked out afresh from the beat (`secs_between`, the tempo lane counted) only when the playhead isn't where the last block left it - a start, a locate, the loop's wrap - so one rule covers every jump (`Rt::trans_samples`/`trans_secs`/`trans_beat`, src/engine.rs). Seconds now follow a tempo lane too.
- **To verify:** `engine::routing_engine_tests::the_transport_counts_samples_on_whatever_the_rate` (from beat 64 at 120 BPM: 1,536,000, then exactly 64 more each 64-frame block through Tempo Nudge held up and a step to 90 BPM; the old formula dropped to 1,480,061 when the nudge began).

`src/engine.rs:3971`: `Transport.samples` is `a0 / bpf`, and `bpf` includes the current tempo, nudge and trim, so it is the beat position re-scaled by today's rate. At beat 64, 120 bpm, holding Nudge up (x1.04) drops it from 1,536,000 to about 1,476,900; a hosted plug-in syncing to samples sees the transport jump back. `seconds` has the same flaw with a tempo lane.

**Fix:** Keep a running sample counter (add n each playing block, reset on locate or loop wrap), and seconds likewise. Test: samples rise by exactly n per block across a nudge and a tempo-lane step.
