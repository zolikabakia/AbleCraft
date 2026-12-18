# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(98).md`](../ISSUES(98).md).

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

### - [x] 641. After Stop, an Arpeggiator or Note Repeat keeps playing the clip's last keys (#472's fix doesn't cover Stop) (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)
- **Fixed:** 2026-12-18 08:08 UTC, on top of commit `b11606a8`. `DevRt::notes_off` now calls `MidiFxState::forget_notes` on every timed MIDI effect (in rack chains at any depth too, as `notes_off` recurses): its held keys, waiting notes, latched notes, echo counts, sounding note and next step are cleared. Every place the write-up names (Stop, the end of a render, back to Arrangement, `sync_with` stopping a deleted clip) goes through `notes_off`.
- **To verify:** `engine::routing_engine_tests::stop_silences_an_arpeggiator_on_a_track_and_in_a_rack`: a chord into an Arpeggiator and a synth (on a track, and in a rack chain) plays, Stop, and after the release the output stays silent. The builder saw it fail without the fix for both the rack and the track case.

`src/engine.rs:3132`: `Rt::stop()` clears `tr.held`, so the clip's note-offs never reach the MIDI effects, and `DevRt::notes_off()` (line 5688) never resets `mfx`, while `midi_fx_timed_apply` runs every block whether or not the transport plays. MIDI Echo, Strum, Humanize and Note Duration still fire their queued notes too. The same happens when a render reaches its end (`render_until`, so frozen and exported tails hold arpeggio notes), in `back_to_arrangement`/`back_to_arrangement_track`, and when `sync_with` stops a deleted clip (lines 2726, 2752). Example: a clip plays a chord into an Arpeggiator and a synth and Stop is pressed mid-chord; the arp still holds the keys and keeps sending note-ons with the transport stopped.

**Fix:** Wherever held notes are dropped, run `let_go_timed` on every timed MIDI effect (in rack chains too), or reset `mfx.held`, `pending`, `next_step` and `sounding` in `notes_off`.

### - [x] 642. An export of the Loop range also holds up to 1023 frames from after the loop end (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)
- **Fixed:** 2026-12-18 08:52 UTC, on top of commit `305248a9`. `render_until` renders, while playing, at most the whole frames left until `end` (by `secs_between`, so a tempo lane counts), and less than a frame left counts as the end: there the notes stop and the tail rings out in 1024-frame blocks as before. Exports, Freeze, Consolidate and clip renders all go through it.
- **To verify:** `engine::export_tests::a_loop_export_stops_at_the_loop_end`: a Loop export of beats 0-4 at 44.1 kHz whose only note starts on beat 4 stays silent (below -90 dB). The builder saw it fail without the fix (-11.7 dB) and with the frames left rounded up (-58.9 dB); the golden sound tests pass.

`src/engine.rs:6720`: `render_until` checks `rt.beat >= end` only between its 1024-frame renders, and with `loop_on` cleared nothing cuts the block at `end`. Example: export Loop 0..16 beats at 44.1 kHz, 120 BPM; the block that straddles beat 16 emits the drum hit on beat 16, which rings through the tail, and an audio clip running past the end plays on about 23 ms and stops with a click.

**Fix:** Render at most the frames left until `end` (as `loop_cut` does for the live loop), or check against `end` per CHUNK.

### - [x] 643. A recording in progress is lost when the output device comes back at another sample rate (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)
- **Fixed:** 2026-12-18 08:18 UTC, on top of commit `841a8205`. `rebuild_at` hands the takes recorded so far (with their slots, the old rate and the old recording latency) to `Rt::old_rate_takes` instead of dropping them; `App::audio_input_tick` picks them up each frame and saves each as a clip at the rate it was recorded at: a slot take in its slot (`place_slot_take`), the rest in the arrangement where they began (`place_audio_takes`, which now takes the rate and latency). The transport still stops at the rebuild, so recording ends there and goes on as a new take only when Play and Record are pressed again.
- **To verify:** `app::app_tests::takes_survive_the_output_coming_back_at_another_rate`: a second recorded at 44.1 kHz on two tracks (one into a session slot), the engine rebuilt at 48 kHz, then one screen tick: both become clips two beats long at 120 BPM, the arrangement one at beat 4. The builder saw it fail with the hand-over turned off ("the arrangement take is kept") and with the takes saved at the new rate (1.8375 beats). A try-out with a real device changing rate mid-recording is still worth doing.

`src/engine.rs:3189`: `Engine::open` calls `rebuild_at`, which does `*self = Rt::new(&song, sr)`. It carries over the readout, metronome, MIDI outputs, chase, clock ports and plug-in states, but drops `takes`, `rec_on`, `slot_rec`/`slot_rec_from`, `spare_chunks` and the transport, so app.rs (line 6236) finds no takes when recording stops. Example: while a vocal is recorded, a Bluetooth headset connects and the default output reopens at another rate through `start_output` (app.rs:7359); the minutes already recorded never become a clip.

**Fix:** Carry `takes` and `slot_rec` (and their start beats) across the rebuild, or hand them to the screen first so they are saved as clips.

### - [x] 644. A clip that doesn't loop and has a start or end marker never fires its follow action (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)
- **Fixed:** 2026-12-18 09:00 UTC, on top of commit `ec1fec64`. The follow time is now the earlier of Follow After's count and `clip_stops_at` (a new helper, also used for where the clip stops: never for a looping clip, else after its part from the start marker to its end), so a clip that doesn't loop acts when it stops at the latest.
- **To verify:** `engine::launch_tests::a_one_shot_clip_follows_when_it_stops`: a 4-beat clip that doesn't loop with follow action Next, once with its start marker at 1 and once with Follow After 2, has the next clip playing just after it stops. The builder saw each case fail without the fix.

`src/engine.rs:3748`: `follow_at` is `started_at + clip.length * follow_after`, but a clip that doesn't loop stops at `started_at + clip_end - start_marker` (line 3805); once `tr.playing` is None the follow check never runs again. Follow After above 1 on a clip that doesn't loop fails the same way. Example: a 4-beat one-shot with its start marker at 1 and follow action Next plays 3 beats and stops; the next clip never launches.

**Fix:** For a clip that doesn't loop, take the follow time from its played length (`clip_end - start_marker`), or fire a pending follow action when the clip ends first.

### - [x] 645. A MIDI Effect Rack, Strum, CC Control and Latch ask for memory on the audio thread (#20 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)
- **Fixed:** 2026-12-18 09:10 UTC, on top of commit `6f591494`. `apply_midi_rack` copies the block's notes to the rack's kept spare list (`mfx.scratch`), fills each chain's kept `ChainRt::evs` and puts the results back on the track's own list (no new `out`, no swap); Strum fills a kept `MidiFxState::chord`; Latch lets go of its held notes in place; CC Control's messages go on a kept `TrackRt::cc_msgs`.
- **To verify:** `engine::playing_alloc_tests::midi_effects_on_busy_chords_ask_for_no_memory`: a chord on every sixteenth through a two-chain MIDI Effect Rack, Strum, CC Control (moving) and Latch into a synth asks for no memory in 320 blocks. The builder saw it fail without the fix (270 allocations, 206 frees) and with only CC Control's old list (39, 39). (First made with the live `Rt::new`, it failed on Linux CI - run 50264867619 - with exactly 8 allocations every block, none on Windows; it now uses `test_rt` - offline, all on one thread - as the other memory tests do. Where those 8 came from isn't known yet: the live engine shares tracks out to other threads, which `test_rt` turns off. The next Linux CI run shows whether the test passes there.)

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
