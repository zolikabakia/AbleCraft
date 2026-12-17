# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(103).md`](../ISSUES(103).md).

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

### - [ ] 641. After Stop, an Arpeggiator or Note Repeat keeps playing the clip's last keys (#472's fix doesn't cover Stop) (High)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)

`src/engine.rs:3132`: `Rt::stop()` clears `tr.held`, so the clip's note-offs never reach the MIDI effects, and `DevRt::notes_off()` (line 5688) never resets `mfx`, while `midi_fx_timed_apply` runs every block whether or not the transport plays. MIDI Echo, Strum, Humanize and Note Duration still fire their queued notes too. The same happens when a render reaches its end (`render_until`, so frozen and exported tails hold arpeggio notes), in `back_to_arrangement`/`back_to_arrangement_track`, and when `sync_with` stops a deleted clip (lines 2726, 2752). Example: a clip plays a chord into an Arpeggiator and a synth and Stop is pressed mid-chord; the arp still holds the keys and keeps sending note-ons with the transport stopped.

**Fix:** Wherever held notes are dropped, run `let_go_timed` on every timed MIDI effect (in rack chains too), or reset `mfx.held`, `pending`, `next_step` and `sounding` in `notes_off`.

### - [ ] 642. An export of the Loop range also holds up to 1023 frames from after the loop end (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)

`src/engine.rs:6720`: `render_until` checks `rt.beat >= end` only between its 1024-frame renders, and with `loop_on` cleared nothing cuts the block at `end`. Example: export Loop 0..16 beats at 44.1 kHz, 120 BPM; the block that straddles beat 16 emits the drum hit on beat 16, which rings through the tail, and an audio clip running past the end plays on about 23 ms and stops with a click.

**Fix:** Render at most the frames left until `end` (as `loop_cut` does for the live loop), or check against `end` per CHUNK.

### - [ ] 643. A recording in progress is lost when the output device comes back at another sample rate (High)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)

`src/engine.rs:3189`: `Engine::open` calls `rebuild_at`, which does `*self = Rt::new(&song, sr)`. It carries over the readout, metronome, MIDI outputs, chase, clock ports and plug-in states, but drops `takes`, `rec_on`, `slot_rec`/`slot_rec_from`, `spare_chunks` and the transport, so app.rs (line 6236) finds no takes when recording stops. Example: while a vocal is recorded, a Bluetooth headset connects and the default output reopens at another rate through `start_output` (app.rs:7359); the minutes already recorded never become a clip.

**Fix:** Carry `takes` and `slot_rec` (and their start beats) across the rebuild, or hand them to the screen first so they are saved as clips.

### - [ ] 644. A clip that doesn't loop and has a start or end marker never fires its follow action (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)

`src/engine.rs:3748`: `follow_at` is `started_at + clip.length * follow_after`, but a clip that doesn't loop stops at `started_at + clip_end - start_marker` (line 3805); once `tr.playing` is None the follow check never runs again. Follow After above 1 on a clip that doesn't loop fails the same way. Example: a 4-beat one-shot with its start marker at 1 and follow action Next plays 3 beats and stops; the next clip never launches.

**Fix:** For a clip that doesn't loop, take the follow time from its played length (`clip_end - start_marker`), or fire a pending follow action when the clip ends first.

### - [ ] 645. A MIDI Effect Rack, Strum, CC Control and Latch ask for memory on the audio thread (#20 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)

`src/engine.rs:5736`: `apply_midi_rack` builds `out` with `Vec::with_capacity`, collects a new `evs` Vec per chain and swaps `tr.events` for it, so the track's kept 512-slot buffer is freed and grows again later. Strum collects per chord (line 1867), CC Control pushes into a per-track `cc_msgs` Vec (line 3970), and Latch's `mem::take(&mut st.held)` drops its capacity (line 2005). Example: a two-chain MIDI Effect Rack on a busy MIDI track calls malloc and free several times in every 64-frame block with notes, which can drop out under allocator contention.

**Fix:** Keep per-chain event lists and a scratch output in `ChainRt`/`DevRt` and swap buffers as `midi_fx_timed_apply` does; give `cc_msgs` and the chord list fixed arrays or kept Vecs.

### - [ ] 646. A quick key tap can hang a note when 64 or more live events wait in one callback (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)

`src/engine.rs:527`: `live_offset` clamps every event index at or past `n-1` to `n-1`, `k` counting events across all tracks, and the block's events are then sorted by `(offset, on)`, so a note-off at the same offset as its note-on goes first. Example: a controller flood, or keys played while no output stream ran, leaves 70 events in `rt.live`; a tap at index 70 (on) and 71 (off) both land at offset 63, the off sorts first and the note keeps sounding.

**Fix:** Keep queue order for live events that share an offset (a stable sort with a sequence key), or carry overflow into the next block instead of clamping.

### - [ ] 699. Syncing the engine still compares every track with every other when it drops removed tracks (#338's fix doesn't cover it) (Low)

- **Status:** Open
- **Found:** 2026-12-17 22:58 UTC, commit `81db5c7` (check by hand of the findings not yet verified)

`src/engine.rs:2759`: `self.tracks.retain(|k, _| alive.contains(k))`, where `alive` (`src/engine.rs:2681`) is a `Vec` of every track's id, so each sync makes tracks × tracks comparisons under the engine lock, on every frame of a knob drag: the growth #338 removed from the per-track search. Example: a Set with 300 tracks makes about 90,000 comparisons per sync.

**Fix:** keep `alive` as a set (or sort it and use `binary_search`), made outside the lock or kept between syncs so the audio side asks for no memory.

### - [x] 593. Every Set hand-over rebuilds the routing plan and Delay Compensation on the audio thread (#20's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:00 UTC, commit `3abf28f` (medium review of part 1)
- **Fixed:** 2026-12-13 UTC, commit `a7a0cb6`. `sync_with` works out the routing plan on the caller's thread and keeps the one in use when the routing is unchanged; a new routing's Delay Compensation is worked out there too, ready for `pdc_for`. `launch_scene` no longer throws the plan away for a tempo.
- **To verify:** proposed proof, by the builder who made the fix (not yet checked by anyone else): test `engine::playing_alloc_tests::a_knob_drag_asks_for_no_memory`, which hands each of the five no-memory Sets over 60 times and counts no allocations in the two blocks after each; it failed with the plan thrown away at each hand-over (1,680 allocations on the demo Set). Moved back from FIXED.md on 2026-12-18: the person's rule is that a fix's own author doesn't validate it.

`src/engine.rs:2742`: `sync_with` sets `self.block_plan = None`, so the next `render_chunk` calls `BlockPlan::new` (`routing_plan`, `track_waves` with its Vecs, a HashSet). The new plan's id changes the PDC key, so `pdc_for` runs `pdc_compute` (about 10 Vecs), builds its `index` HashMap, collects the starts and makes a new Arc, all inside the callback. Dragging a knob hands the Set over every frame (about 60 times a second), so a big Set gets dozens of allocations per callback while knobs move. `playing_asks_for_no_memory` plays without syncing, so it doesn't see this.

**Fix:** build the BlockPlan (and the Pdc where possible) in `sync_with`, on the screen's thread, and hand the audio thread the finished value; add a sync to the no-memory test.