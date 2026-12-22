# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(69).md`](../ISSUES(69).md).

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

### - [ ] 822. A recording longer than about 4 minutes still grows the take's chunk list on the audio thread (#18 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 13:25 UTC, commit `8b5b37d3` (Cycle 5 medium review, part 1)

`src/engine.rs:1328`: `Take::push2` pushes each chunk onto `self.chunks`, made with room for 256 (`Vec::with_capacity(256)`, line 4271). After 256 chunks (about 4.3 minutes at 48 kHz, 2.1 at 96 kHz) that Vec reallocates and copies in the audio callback, and again at every doubling. The first `self.takes.entry(..).or_insert_with(..)` also allocates in the callback when a take starts. #18's fix made the chunks themselves ahead of time, not the list that holds them.

**Fix:** Reserve the take's chunk list and its map entry on the screen's side (for example in `keep_take_room`, next to the spare chunks), or keep the chunks in a fixed, preallocated structure; test with the allocation counter over a take of more than 256 chunks.

### - [x] 823. A sidechained effect in a drum pad's chain or a kit return never gets its key (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 13:25 UTC, commit `8b5b37d3` (Cycle 5 medium review, part 1)
- **Fixed:** 2026-12-22 14:54 UTC. `kit_with_pad_fx` is given the block's sidechain buffers and runs the effects of a pad's own chain and of a kit return through `run_keyed` with their key, as on a track or in a rack's chain; `sidechains_deep` walks the kit returns too, so the key track is kept and put first (`src/engine.rs`).
- **To verify:** `engine::routing_engine_tests::keyed_compressors_in_a_kits_return_and_pad_chain_duck` (fails with the kit's effects given no key: no ducking; and with the returns not walked: the key track isn't kept).

`src/engine.rs:5699`: `kit_with_pad_fx` runs those effects with `run_effect(dv, .., None)` (lines 5655 and 5699), so no key is passed. `sidechains_deep` (line 1802) walks `d.chains` but not `d.kit_returns`, so the key track is not added to `sc_wanted`/`sc_bus` and `track_waves` does not order it before the kit's track. `pdc_for` still works out an `sc_lag` for these devices; the test at line 9034 checks only that lag. A compressor in a kit return keyed from the kick never ducks.

**Fix:** Pass the sidechain bus (or the key) into `kit_with_pad_fx` and run devices with `sc_src` through `keyed_sidechain`/`run_keyed` as `process_rack` does; walk `kit_returns` in `sidechains_deep`. Test: a keyed compressor in a kit return ducks under its key track.

### - [x] 824. Changing a Chord or Scale effect while a key is held leaves notes hanging (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 13:25 UTC, commit `8b5b37d3` (Cycle 5 medium review, part 1)
- **Fixed:** 2026-12-22 14:47 UTC. Chord and Scale remember what each held key's note-on became (`MidiFxState::became`, by id - or by key for a note without one - with room kept when the device is made, so the audio thread asks for no memory); a note-off ends those notes rather than what the settings in force would make (`midi_fx_apply`, now given the device's state at every caller, `src/engine.rs`).
- **To verify:** `engine::midi_rack_tests::a_held_key_ends_what_chord_or_scale_made_of_it` (a 4-tone chord switched to 3 tones while held; Scale's root moved under an id-less note; each half fails with the record off: a note keeps sounding).

`src/engine.rs:1653`: `midi_fx_apply` builds note-offs from the settings in force now, not those the note-on used. In `midi_chord` every chord tone shares the key's id, so after a switch to a chord with fewer tones `deliver_notes` ends one tone per note-off and the rest drone. `midi_scale` (line 1626) snaps the note-off to wherever the new root, scale or transpose puts it, so a note without an id (a pad clicked on screen) or one sent to hardware by `send_midi_out` (by pitch) gets its note-off on the wrong key. #703 fixed this for `midi_pitch` only.

**Fix:** Remember the pitches each note-on became (by id or input pitch) in the device's `MidiFxState` and send the note-offs to those. Test: hold a key on a 4-note chord, switch to 3 notes, release: all four tones end; the same for Scale's root change with an id-less note.
