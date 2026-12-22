# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(62).md`](../ISSUES(62).md).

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

### - [x] 801. A clip already stopped (its Stop queued) starts again on the next Play (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:00 UTC, commit `289e3b8e` (Cycle 4 medium review, part 1)
- **Fixed:** 2026-12-22 10:49 UTC. `Rt::stop` keeps ready what was queued for the track rather than the clip playing: a queued Stop keeps nothing, a queued launch keeps its slot (`src/engine.rs`).
- **To verify:** `engine::routing_engine_tests::a_queued_stop_or_launch_wins_over_the_playing_clip_at_the_next_play` (fails with the old rule: the stopped clip plays again).

`src/engine.rs:3386`: In `Rt::stop`, `resume` is taken from `tr.playing` without looking at `tr.queued`, so a pending `Pending::Stop` (a track's Stop button, a scene launch or a Stop follow action) is ignored, and a launch queued for another slot is replaced by the clip that was playing. Clip in slot 2 playing with 1-bar quantization: the track's Stop button pressed, then the transport stopped before the bar line: the next Play starts slot 2 again.

**Fix:** In `stop()`, when `tr.queued` is `Some((Pending::Stop, _))` set `resume` to None; when it is `Some((Pending::Launch(s), _))` resume `s` rather than `tr.playing`.

### - [x] 802. A MIDI Effect Rack inside another rack's chain doesn't change the notes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:00 UTC, commit `289e3b8e` (Cycle 4 medium review, part 1)
- **Fixed:** 2026-12-22 10:55 UTC. In a rack's chain, a nested MIDI-only rack now works on the chain's notes (`apply_midi_rack`) for the devices after it, in `process_rack` and for a muted chain's note-offs in `chain_note_offs` (`src/engine.rs`).
- **To verify:** `engine::midi_rack_tests::a_midi_effect_rack_inside_a_chain_changes_the_notes` (fails without either half: the synth gets 60, not 72; the muted chain's note-off leaves 72 sounding).

`src/engine.rs:6299`: MIDI racks are handled only at track level (`midi_only_rack` -> `apply_midi_rack`). Inside a chain, `process_rack` treats every nested `rack` as an audio rack: its chains' MIDI effects change only their own copy of the events, never handed back to the outer chain, and the inner rack's sum overwrites the chain's buffer. An instrument rack's chain of [MIDI Effect Rack (Chord or Pitch +12), Sampler] plays the notes unchanged; an Arpeggiator in the inner rack runs on a copy nobody hears.

**Fix:** In the chain loop of `process_rack` (and in `chain_note_offs`), when `midi_only_rack(dv)` call `apply_midi_rack` on the chain's events and continue, before the audio path.
