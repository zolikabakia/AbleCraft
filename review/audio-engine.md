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

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 13:25 UTC, commit `8b5b37d3` (Cycle 5 medium review, part 1)
- **Fixed:** 2026-12-22 17:55 UTC. As review/solutions.md: a take's chunk list is one the screen made ahead (`Rt::spare_lists`, `TAKE_LIST_ROOM` = 512 chunks, kept by `keep_take_room` with room in the `takes` map too); a live take running low gets a list twice as long made outside the lock, the chunk headers moved over under it and the old list dropped after; the app's hand-off takes finished takes out with `extract_if`, so the map keeps its room. Slot takes use the same path (`src/engine.rs`, `src/app.rs`).
- **To verify:** `engine::take_chunk_tests::a_long_recording_asks_for_no_memory_in_render` (600 s recorded through `render` with `keep_take_room` between blocks; fails at the first recording block with the list made in `render`, and at second 512 with the growth off).

`src/engine.rs:1328`: `Take::push2` pushes each chunk onto `self.chunks`, made with room for 256 (`Vec::with_capacity(256)`, line 4271). After 256 chunks (about 4.3 minutes at 48 kHz, 2.1 at 96 kHz) that Vec reallocates and copies in the audio callback, and again at every doubling. The first `self.takes.entry(..).or_insert_with(..)` also allocates in the callback when a take starts. #18's fix made the chunks themselves ahead of time, not the list that holds them.

**Fix:** Reserve the take's chunk list and its map entry on the screen's side (for example in `keep_take_room`, next to the spare chunks), or keep the chunks in a fixed, preallocated structure; test with the allocation counter over a take of more than 256 chunks.

### - [ ] 843. Chord and Scale's record of held keys is never cleared, so the #824 fix wears out and can end the wrong notes (came in with #824's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/engine.rs:147`: `MidiFxState::became` loses an entry only on that key's note-off. Stop clears `tr.held`/`tr.live_held` (no note-offs), `forget_notes`/`notes_off` reset only timed effects, and a switched-off Chord never sees note-offs. Stale entries pile up to the 128 kept, after which nothing is recorded. A clip note keeps its id (`clip_note_id`), so after Stop and a chord change its note-off takes the stale entry and the new chord's extra tone hangs.

**Fix:** Clear `became` in `DevRt::notes_off`/`forget_notes` for midi_chord/midi_scale and when the device is switched off. Test: play through Chord, Stop mid-chord, change the chord, play and release: nothing hangs; 200 stops leave the record empty.

### - [x] 844. Back to Arrangement (or deleting the playing clip) while playing leaves notes hanging on an external synth (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 20:11 UTC. One routine, `TrackRt::cut_notes`: it forgets the held notes, lets the instruments go and sends every note in `ext_on` its note-off to its port and channel at once. Used wherever a session clip's notes are cut while playing: `back_to_arrangement`, `back_to_arrangement_track`, and `sync_with` for a playing clip deleted or not found (src/engine.rs). (The offline render's end leaves it: it has no MIDI out.)
- **To verify:** `engine::routing_engine_tests::a_stopped_session_clip_lets_go_of_the_external_synths_notes` (a track on a MIDI port holding a long note: Back to Arrangement, the one-track Back to Arrangement and deleting the playing clip each send its note-off; each fails with the note-offs left out).

`src/engine.rs:3350`: `back_to_arrangement`/`back_to_arrangement_track` clear `tr.held` and call `notes_off` only on internal devices; `tr.ext_on` keeps the notes, and the release at line 4408 needs `!playing || t.output.is_empty()`, false for a MIDI To port track. The same in `sync_with` when a playing clip is deleted or not found (lines 2984-2990, 3009-3016).

**Fix:** On these paths send note-offs for `tr.ext_on` (as `release_midi_out` does per track), or end the held notes now (`h.1 = frame`) instead of clearing them. Test: a track routed to a MIDI port playing a long note; Back to Arrangement while playing sends its note-off.
