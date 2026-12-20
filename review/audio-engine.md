# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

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

### - [x] 646. A quick key tap can hang a note when 64 or more live events wait in one callback (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 1, audio engine)
- **Fixed:** 2026-12-20 17:22 UTC, on top of commit e9ab265d. render_chunk plays only the first n live events of the queue (one per sample) and keeps the rest, in order, for the next block (drained in place, nothing asked for); the keyboard's other messages queued after them wait with them
- **To verify:** engine::routing_engine_tests::a_tap_behind_a_flood_of_live_events_ends (fails with every event played in one block: notes keep sounding at 0.21)

`src/engine.rs:527`: `live_offset` clamps every event index at or past `n-1` to `n-1`, `k` counting events across all tracks, and the block's events are then sorted by `(offset, on)`, so a note-off at the same offset as its note-on goes first. Example: a controller flood, or keys played while no output stream ran, leaves 70 events in `rt.live`; a tap at index 70 (on) and 71 (off) both land at offset 63, the off sorts first and the note keeps sounding.

**Fix:** Keep queue order for live events that share an offset (a stable sort with a sequence key), or carry overflow into the next block instead of clamping.

### - [x] 699. Syncing the engine still compares every track with every other when it drops removed tracks (#338's fix doesn't cover it) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 22:58 UTC, commit `81db5c7` (check by hand of the findings not yet verified)
- **Fixed:** 2026-12-20 17:18 UTC, on top of commit 8d680880. Rt::sync_with drops removed tracks through keep_only: the live ids sorted once and binary-searched, not scanned once per track
- **To verify:** engine::keep_only_tests::dropping_removed_tracks_compares_little (counts comparisons: 1,500,500 for 2,000 tracks with the old scan, under 100,000 now)

`src/engine.rs:2759`: `self.tracks.retain(|k, _| alive.contains(k))`, where `alive` (`src/engine.rs:2681`) is a `Vec` of every track's id, so each sync makes tracks × tracks comparisons under the engine lock, on every frame of a knob drag: the growth #338 removed from the per-track search. Example: a Set with 300 tracks makes about 90,000 comparisons per sync.

**Fix:** keep `alive` as a set (or sort it and use `binary_search`), made outside the lock or kept between syncs so the audio side asks for no memory.

### - [x] 701. An Audio Effect Rack with no chains silences its track (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 11:44 UTC, on top of commit `402d4055`. `process_rack` returns at once when the rack has no chains, leaving the track's sound as it is.
- **To verify:** `engine::routing_engine_tests::an_empty_rack_lets_the_sound_through`: a synth followed by a rack with no chains is heard. The builder saw it fail without the fix (peak 0).

`src/engine.rs:6017`: `run_devices_tuned` calls `process_rack` for any rack that is on, not faulted and not MIDI-only; with no chains the chain loop never runs, so the zeroed `sum` is copied over `buf`. The rack view allows a rack with no chains ('No chains yet: + adds one.'). Example: drop an empty rack after a synth, or on an audio track: the track goes silent, and the rack shows nothing to explain it.

**Fix:** Return early from `process_rack`, leaving `buf` as it is, when `d.chains` is empty and the rack isn't an instrument rack (or skip the call in `run_devices_tuned`).

### - [x] 702. After Stop, or switching Latch off, while a key is down, Latch never lets go of its notes again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 11:49 UTC, on top of commit `f0647afa`. `MidiFxState::forget_notes` (Stop, the end of a render) and `let_go_timed` (Latch switched off) clear the keys Latch counts as down (`mfx.down`) with the rest.
- **To verify:** `engine::midi_fx_tests::latch_lets_go_again_after_a_stop_with_a_key_down`: a key held through Stop, and through Latch switched off, then two chords: the second lets the first go. The builder saw each case fail without its line.

`src/engine.rs:124`: `forget_notes` and `let_go_timed` (line 1680) clear `held` and `latched` but not `mfx.down`. Stop also clears `live_held`, so that key's note-off is dropped in `render_chunk` (line 3942) and never reaches the Latch; its pitch stays in `down`, so the `st.down.is_empty()` check (line 2046) never passes again. Example: hold C on a track with Latch (non-toggle), press Stop, release C; play, press chord A, release, press chord B: A is never let go, and every later chord stacks up until the next Stop.

**Fix:** Clear `st.down` in both `forget_notes` and `let_go_timed`.

### - [x] 703. Pitch in 'drop' range mode throws away note-offs, so a note hangs when the range or transpose changes while it is held (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 11:52 UTC, on top of commit `d1c1ef72`. Pitch's 'drop' range mode drops only note-ons outside the range; a note-off always goes on (transposed like the rest).
- **To verify:** `engine::midi_fx_tests::pitch_drop_mode_lets_every_note_off_through`: in Drop mode, range 48-72, a note-on at 80 is dropped; with the range lowered to 55 under a held 60, its note-off still comes. The builder saw it fail without the fix.

`src/engine.rs:1566`: With range mode 'drop', `retain_mut` drops note-offs as well as note-ons outside Lowest..Highest. If the range or transpose changes while a note is held, its note-off falls outside and is dropped; the id lookup in `deliver_notes` can't help as no note-off arrives. Example: Drop mode, range 48..72, hold 60, lower Highest to 55 and release: the synth's note sounds forever.

**Fix:** Always let note-offs through (`!e.on` keeps the event), as the rack zones (#569) and the velocity Gate already do.

### - [x] 704. MIDI Echo and Strum time a copy's note-off from the setting at release, so it can come before its note-on and the note hangs (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 11:57 UTC, on top of commit `13b26257`. Echo's echo note-offs and Strum's later note-offs go through a new `off_after_its_on`: scheduled at the current setting's time, but never before that copy's own note-on still waiting in `pending`.
- **To verify:** `engine::midi_fx_tests::a_shorter_echo_or_strum_leaves_no_copy_hanging`: Echo at 1/4 then 1/32, and Strum's spread from 400 to 5 ms, each shortened 100 ms in and the keys let go: every note that starts ends. The builder saw each fail without its part of the fix.

`src/engine.rs:1883`: Echo schedules echo note-offs at `step * k` from the current time or rate; Strum (lines 1897-1901) at `k * spread` from the current spread. If the setting shrinks while a key is held, a copy's note-off comes before its own delayed note-on, ends nothing, and the note-on that follows never ends. Example: Echo synced at 1/4 (about 24000 frames at 120 BPM), press a key, set the rate to 1/32, release after 100 ms: echo 1's note-off comes about 3000 frames after the release, before its note-on, and echo 1 hangs.

**Fix:** Keep the delay used at note-on for each copy (or its absolute on-time) and schedule the note-offs from it.

### - [x] 705. A plug-in inside a rack chain or a drum-kit return opens no editor and its devices get no meter or scope (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 12:02 UTC, on top of commit `999927a2`. A new `find_dev_mut` searches a track's devices and their racks' chains and kits' returns at any depth; `open_editor`, `editor_handle`, `hosted_state` and `probe` all use it, and the window asks for the meters of the devices inside chains and returns of the selected track too.
- **To verify:** `engine::routing_engine_tests::a_device_in_a_rack_chain_has_its_editor_and_meter`: a Utility inside a rack chain after a synth is found by `probe` with a level, and `open_editor` reaches it. The builder saw it fail without the fix. (A hosted plug-in's editor in a chain needs a try-out with a real plug-in.)

`src/engine.rs:2673`: `open_editor`, `editor_handle` and `probe` (line 2947) search only each track's top-level `devs`, while `hosted_state` searches racks and kit returns at any depth. Example: put a VST3 synth in an Instrument Rack chain and open its editor: 'that device is not running'; a compressor in a rack chain never shows gain reduction or a meter.

**Fix:** Use the same recursive search as `hosted_state` (chains and returns) in all three.

### - [ ] 706. A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#571, #586 and #593 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/engine.rs:3509`: When the compensation key changes (a device switched on or off, a plug-in changing its latency, the round trip moving), `pdc_for` builds a `HashMap` (`index`), collects `starts` into a `Vec`, may run `pdc_compute` (several Vecs) and makes a new `Arc<Pdc>`, dropping the old one inside the callback. Example: while playing, switch a look-ahead limiter on and off: each toggle allocates and frees a map, a Vec and an Arc in the callback.

**Fix:** Keep the uid-to-index map in `BlockPlan`, walk `song.tracks` and `song.returns` without collecting, and hand the old `Arc<Pdc>` back to the screen thread to drop; cover the path with an alloc-count test.

### - [x] 707. A track whose Audio To goes to another (non-group) track exports a silent stem (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:29 UTC, commit `156ab2cb` (medium review of part 1, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 12:11 UTC, on top of commit `a6746594`. `stem_song` follows the stem track's Audio To path through `routing_plan`'s `audio_to` and keeps each track on it heard, with that track's own clips (arrangement and slots) taken out, so the stem holds the track's sound through it and nothing else. A destination still takes the sound in only as it does when playing (Monitor In, or Auto and armed).
- **To verify:** `engine::routing_engine_tests::a_stem_follows_audio_to_another_track`: a synth track with Audio To a plain audio bus (Monitor In) that has a clip of its own: the synth's stem holds its sound, and with the synth's notes gone the stem is silent (the bus's clip isn't in it). The builder saw it fail without the fix.

`src/engine.rs:6860`: `stem_song` keeps unmuted only the track, its group ancestors and, for a group, its members; `Song::ancestors` follows `group` links only, so a destination track named by Audio To is muted and `mix_out` gives the routed sound a gain of 0. `render_track` handles this by clearing `output` and `group` (#660); `stem_song` doesn't. Example: track A has Audio To 'B-Bus', an audio track that isn't a group; export 'Main mix and each track': A's stem is silence.

**Fix:** Keep every track on the stem track's Audio To path unmuted (from `routing_plan`'s `audio_to`), or send the stem track straight to Main as `render_track` does.
