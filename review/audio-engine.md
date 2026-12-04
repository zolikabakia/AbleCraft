# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [x] 1. A panic in a worker thread freezes the audio thread (High)

- **Status:** Verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Device code that panics is caught on the workers and the audio thread (the track is silent for the block, `DSP_PANICS` counts it); the audio thread no longer waits for good. No test yet: no device panics on purpose.
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Completed by #227 and #316: every path that runs device code catches a panic.
- **Verified:** 2026-12-04 12:23 UTC, by the test `a_panicking_device_never_stops_the_audio`
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #227

`src/engine.rs:298` (`Pool::new`) and `Pool::run`: each worker runs `job.run()` and then
sends "done". If a track's device code panics on a worker (an index out of range in a DSP routine,
say), that worker thread ends without sending "done". With two or more workers the other workers
still hold the "done" sender, so `spin_recv(&self.done, ...)` at `:332` falls through to a blocking
`recv()` that never returns. The audio thread stops for good while holding the engine lock: no
sound, and every part of the interface that takes the lock hangs too. Later jobs sent to the dead
worker fail and run on the audio thread, so only the first hang matters, but it is permanent.

**Fix:** in the worker loop, wrap the job:
`let ok = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe { job.run() })).is_ok();` and
always send "done" (with `ok`). On a failure, mark that track as faulted (silence it and report
"<device> stopped working" through `problems`) instead of running it again. Do the same around the
jobs the audio thread runs itself. Add a test with a device that panics and assert `run` returns.

### - [x] 5. The worker pool allocates on the audio thread (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The jobs a full queue sends back are kept in a fixed array; no allocation.

`src/engine.rs:317`: `let mut mine = vec![];` is filled every block. An allocation on the audio
thread can wait on the memory allocator's lock.

**Fix:** keep a `Vec<DevJob>` in the pool (or in `Rt`) and `clear()` it each block, or run the
local jobs straight from the `jobs` slice by index (`k % (w + 1) == 0`) plus a small fixed array
for the ones a full queue sent back.

### - [x] 17. The arrangement loop drops notes on its first beat (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca` (part 1 of the full `src/` review)
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. A block that would cross the loop end stops there (`loop_cut`), and the block after the wrap plays notes from the loop start itself.
- **Verified:** 2026-12-04 05:42 UTC, by the test `the_arrangement_loop_plays_its_first_beat_every_time`

`src/engine.rs:2583` (`render_chunk`): the block that crosses the loop end only emits notes up to
the end (`a_lim`), but the playhead still moves forward by the whole block (`self.beat += span`),
and the wrap at `:2563` only subtracts `loop_len`. So the next block starts at
`loop_start + overshoot`, and a note exactly on the loop start fails `g < lo` in `emit_notes`.
Audio clips also play a short piece from past the loop end.

Example: loop 0–16 beats, a note at beat 0, 44.1 kHz. The block covering 15.999–16.002 stops at
16.0, the next starts at about 0.0015, and the downbeat note is never played on any repeat.

**Fix:** split the block at the loop end, so the next block starts exactly at `loop_start`; or,
when wrapping, also emit notes and mix audio for the rest of the block from `loop_start`. Add a
test with a note on the loop start that must sound on every pass.

### - [ ] 18. Long recordings reallocate the take on the audio thread (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2886`: each take is a `Vec<f32>` grown with `push` in the audio callback, under the
engine lock. Every time it doubles, the whole take is copied there: on a 10-minute stereo take at
48 kHz (about 230 MB) one copy moves about 128 MB in a single callback, tens of milliseconds
against a 1–5 ms buffer, so both the output and the recording glitch.

**Fix:** pass the input to a writer thread through a lock-free ring, or record into fixed chunks
that another thread reserves ahead of time.

### - [ ] 19. The worker threads are started on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2644`: `Pool::new(threads - 1)` is called from `render_chunk`, so the operating
system threads are created (and their names formatted) in the audio callback, under the engine
lock: the first time multithreading starts, and whenever the thread setting changes during
playback. That can take milliseconds and drop a buffer.

**Fix:** build or resize the pool on the interface side (in `sync_with`, or when `perf::THREADS`
changes) and only hand it over under the lock.

### - [ ] 20. Many more allocations on the audio thread every block (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

Beyond #5, the audio thread allocates on every block in: `process_rack` (`src/engine.rs:4432`,
two `vec![0.0; n]` per rack), `mix_out` (`:3367`, `send_vals`), `render_chunk` (`:2587`,
`send_pre`; `:2665`/`:2671`, `taps`/`audio_in`), `modulate` (`:1819`, a clone of `mod_targets`;
`:1701`, `notes`), `input_channels` (`:1660`, a `to_vec` per monitored or Ext track, used at
`:2870`/`:4146`/`:4187`), `expression_msgs` (`:3637`), the Arpeggiator's `keys`/`seq`
(`:1562`–`:1566`), Chord's `shifts` (`:1176`), and `lag_block`/`sline` when a delay length
changes (`:788`/`:3389`). About 750 blocks a second, several allocations each: any wait on the
allocator's lock (the interface freeing a big Set, say) becomes a dropout.

**Fix:** fixed `[f32; CHUNK]` arrays, or scratch buffers kept in `DevRt`/`TrackRt`/`Rt` and cleared
each block. Fix together with #5.

### - [ ] 21. The output waits on a lock shared with the input callback (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2548`: every chunk takes a blocking `lock()` on the sound-card input FIFO, which the
input callback also holds while it pushes a whole buffer and trims it (`:4756`–`:4764`). The input
callback can run on a lower-priority thread, so with an armed or monitored audio track the output
can miss its deadline (priority inversion).

**Fix:** a lock-free single-producer, single-consumer ring for the input; at least `try_lock`, and
count a busy lock as an input underrun.

### - [ ] 22. An Arpeggiator switched off and on keeps released keys and bursts notes (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:1558`: while a timed MIDI effect (Arpeggiator, Note Repeat) is off,
`midi_fx_timed_apply` is skipped (`:2915`), so its held keys miss their note-offs and
`st.next_step` keeps an old frame. When it is switched on again it plays keys no longer held, and
the `while let Some(at) = st.next_step` loop fires one step per missed interval, all at offset 0:
after 10 s off at 1/16 notes, about 80 note-ons in one block.

**Fix:** when the device is switched off or skipped, clear `held`, `next_step` and `sounding`, and
send note-offs for what it was playing; clamp `next_step` to at least `frame0` before the loop.

### - [ ] 23. Launching a scene with a tempo clones the whole Set under the lock (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/engine.rs:2203` (`launch_scene`): `(*song).clone()` of the whole Set, and freeing the old
`Arc<Song>`, both happen under the engine lock. The comment on `sync_with` measures this as 27 ms
on the stress-test Set, so the audio callback waits on `rt.lock()` and drops out.

**Fix:** keep the tempo in a field outside `Song`, or use `Arc::make_mut` when the count is 1, or
prepare the new Song before taking the lock, as `sync_song_counted` does.

### - [ ] 24. A Hi-Quality effect on a wider bus allocates on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/oversample.rs:234`: `widen()` pushes new `Lane`s, `big` buffers and key vectors in `process`
when an effect gets more channels than it was prepared for (more than 6), and an effect that was
never prepared runs `prepare_room` there (`:230`).

**Fix:** prepare for the widest bus the engine can send, or have the engine call `prepare` with the
real channel count when it syncs.

### - [ ] 25. The FFT quietly takes a lock, or skips the transform, on bad input (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:10 UTC, commit `98281ca`
- **Re-checked:** 2026-12-04 05:05 UTC, still present (part 1, second pass)

`src/fft.rs:222`: `process_with_scratch` falls back to `process()`, which locks `self.scratch`,
when the caller's scratch is too small (a `Scratch::default()`, say), so a spectral effect can
take a mutex on every block without anyone noticing. And `run` returns without transforming when
the buffer is shorter than the plan, so the caller reads its input back as if it were a spectrum.

**Fix:** `debug_assert!` the scratch size instead of falling back to the lock, and make a short
buffer an assertion or an error, not a silent no-op.

### - [ ] 203. A delay or reverb can switch itself off before its echo comes out (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:4306` (`run_effect`) rests an effect after 3 blocks (192 samples) of silence in and out, but a Tempo Echo's first repeat, a reverb's predelay or a frozen echo loop can be silent much longer. A short drum hit into Tempo Echo at 500 ms leaves about 24,000 silent samples before the first repeat, so the effect rests and the echo is lost; its stale buffer then plays at the wrong time when new sound wakes it.

**Fix:** rest only after the output has been quiet for at least the effect's tail (`tail_samples()` plus latency, or the delay buffer's length), and never while Freeze is on.

### - [x] 204. Recording plays at the wrong speed and pitch when input and output rates differ (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The input is opened at the output's rate when the card can; otherwise it is converted as it comes in (`Resample`, tested by `an_input_at_another_rate_is_converted`). Not tried on hardware with two rates.
- **Reopened:** 2026-12-04 06:00 UTC: the review of the fixes found the fix incomplete, see #220
- **Fixed:** 2026-12-04 07:33 UTC, with #220 (the rate is followed again after the output device changes rate). Status brought in line on 2026-12-04 18:59 UTC; still not tried on hardware with two rates.

`src/engine.rs:4746`: `start_input` opens the input at its own default rate and `render_chunk` reads one input frame per output frame, with no resampling and no check. A USB microphone at 44.1 kHz with speakers at 48 kHz gives takes that play about 8.8 % fast and high, and the input queue keeps running dry, so monitoring crackles.

**Fix:** open the input at the output's rate (a supported config with `sample_rate == rt.sr`), resample, or refuse with a clear message.

### - [ ] 205. Reopening the output at another sample rate drops MIDI out, chase and plug-in state (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)

`src/engine.rs:4926`: `*rt = Rt::new(&song, sr)` keeps only the metronome, readout and input queue; `midi_out`, `out_ports`, `clock_ports` and `chase` are lost (the app sets the MIDI ones only at startup). `rt.song` is already the grooved copy, so the groove is applied twice, and hosted plug-ins go back to their last-saved state. Switching from a 44.1 kHz interface to 48 kHz headphones stops external synths and MIDI clock for the rest of the session.

**Fix:** rebuild from the UI's own Set (or `sync_song`) and carry over `midi_out`, `out_ports`, `clock_ports`, `chase` and the device instances, or have the UI apply them again after a reopen.

### - [ ] 206. Notes hang when a pitch-changing MIDI effect changes while a key is held (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:462` (`deliver_notes`) finds the sounding note by its id but sends the note-off at the new pitch `e.pitch`, not the one it started at. Hold C3 through Pitch +5 (F3 sounds), move Semi to +7 or switch Pitch off, let go: the note-off goes to G3 or C3 and the Subtractive Synth keeps F3 sounding until Stop.

**Fix:** when a note is matched by id, send `note_off_id` with the stored pitch `sounding[k].0`.

### - [ ] 207. Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3976`: old chains are matched to new ones by position, and `prepare_devices` (`:3678`) skips device ids the engine already has, so moved devices are created, prepared and analysed in `sync_devices` under the engine lock. The same applies to kit returns (`:3993`) and a device moved to another track or rack. Deleting chain A of [A, B] where B holds a Cycle Blend and a hosted reverb stalls the audio, cuts the reverb tail and loses the plug-in's unsaved state.

**Fix:** pool all of the rack's old chain devices by id before rebuilding, and have `prepare_devices` also prepare devices whose place (track, rack, chain) changed.

### - [ ] 208. Export, freeze and bounce are cut short or padded when the Set has a tempo lane (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:5161`: the length is worked out from the static `song.tempo`, but rendering follows the tempo lane (`render_chunk`, `:2511`); `render_track` (`:5280`) does the same for freeze and bounce. A 64-bar song at 120 BPM that drops to 90 BPM for its second half exports 128 s and misses about the last 32 s.

**Fix:** render until `rt.beat >= end`, then add the tail frames, instead of a fixed frame count.

### - [ ] 209. Automation and modulators on a return track's devices do nothing (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3116`: the returns' loop only calls `run_keyed`; it never calls `apply_device_auto` with the return's `auto` lanes, nor `modulate` for its modulators. Automation drawn for Reverb Decay on Return A, or an LFO on a return's filter cutoff, is ignored in playback.

**Fix:** in the return loop, run the same modulator and automation steps as for tracks (`run_devices_tuned`), with `a0` while playing.

### - [ ] 210. An Arpeggiator Gate above 100 % makes repeated notes shorter (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:1620`: each step queues a note-off at `at + gate`, which lands after the next step has started the same pitch again, clears `st.sounding` and cuts the new note. With one key held at Gate 150 %, every note after the first is cut half a step in; Chord style (`:1615`) double-triggers and then cuts its voices.

**Fix:** don't queue a gate note-off past the next step for a note the step-boundary note-off already ends, or drop pending note-offs for a pitch when it starts again.

### - [ ] 211. MIDI Echo sends note-offs for echoes that never sounded, cutting later notes (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:1317`: the `vel < 1` break only applies to note-ons, so every original note-off still queues `repeats` echo note-offs; for an id not sounding, `deliver_notes` falls back to the oldest note of that pitch. With Feedback 0 % and Repeats 8, playing the same key again soon after releasing it ends the new note early.

**Fix:** remember how many copies each note-on actually made (by id) and queue only that many note-offs.

### - [ ] 212. Devices on the Main track get automation late, no modulators and no sidechain (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3141`: Main's automation is applied after `run_effect`, so a block late; modulators on Main never run; and a sidechain on a Main device is passed `None` (`sc_wanted` leaves Main out). A compressor on Main keyed from the kick never ducks, and an LFO on a Main EQ does nothing.

**Fix:** on Main, apply automation and run modulators before the devices, and pass the sidechain through `run_keyed` with Main's uid in `sc_wanted`.

### - [ ] 213. Muting a chain in a MIDI Effect Rack while notes play leaves notes hanging (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:4369`: a muted chain is skipped completely, so note-offs for notes it changed never reach the instrument, and note-offs a timed effect in it was holding back (Note Length, Echo) never come out. With chain A (Pitch +12) and chain B, hold C3, mute A, release: C4 hangs until Stop.

**Fix:** keep feeding note-offs, and running the pending queue, through muted chains; drop only their note-ons.

### - [ ] 214. Changing a track's MIDI To port during a note leaves it stuck on the old synth (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3762`: the note-off goes to the new port, `ext_on` has no matching entry, and the clean-up at `:2966` never runs while playing with an output set. Switching MIDI To from Synth A to Synth B mid-note leaves Synth A ringing until the transport stops.

**Fix:** when a track's port or channel changes, send note-offs for its `ext_on` entries on the old port, and match note-offs on port, channel and pitch.

### - [ ] 215. Launching a scene also launches deactivated clips (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:2212` (`launch_scene`) only checks `is_some()`, while `launch` refuses inactive clips and `launch_row` treats them as empty. A deactivated clip in the scene stops the track's playing clip and runs silently, and can still fire follow actions.

**Fix:** check `c.active` the same way as `launch_row`.

### - [ ] 216. A return track's sends to other returns are silently dropped (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:3130`: `mix_out` for returns gets an empty bus list, so `ret.get_mut(si)` is always `None`, though the model keeps send values for returns (see #56). Turning up Return A's send to Return B sends nothing.

**Fix:** mix return-to-return sends (guarding against feedback loops), or remove and hide those sends.

### - [ ] 217. Exporting the loop range leaves out notes that began before the loop (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:05 UTC, commit `3c2e5d3` (part 1, second pass with no finding limit)

`src/engine.rs:5159`: `export_with` sets `rt.playing = true` directly instead of calling `play()`, so `chase_pending` stays false even with Chase MIDI Notes on. A pad chord held from bar 1 through bar 9, exported with a loop of bars 5–9, has no pad until the next note-on.

**Fix:** set `rt.chase_pending = true` (or call `rt.play()`) after positioning.

### - [x] 220. After the output device changes rate, recording runs at the wrong speed again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `open()` opens the input again when the output's rate changes.

`src/engine.rs:4845`: `start_input` reads the output rate once and builds the input format and the `Resample` step from it (the fix for #204). `open()` rebuilds `Rt` at a new rate but keeps the running input stream and its queue. Input at 48 kHz, output switched from 48 to 44.1 kHz: takes play about 8.8 % slow and low, and the input queue overflows.

**Fix:** when `open()` changes `rt.sr` while an input stream runs, stop and restart the input, or update the resampler's step.

### - [x] 221. Starting just past the loop end fires up to a beat of notes at once (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The notes from the loop start are played only when the wrap overshot by at most two frames.
- **Re-checked:** 2026-12-04 14:34 UTC: the fix is in place (`src/engine.rs:2699` plays from the loop start only after a cut at the loop end or an overshoot of at most two frames); still to be verified by a test

`src/engine.rs:2646`: after any wrap (the fix for #17), `e0` is set to `loop_start`, so `emit_notes` plays every note from the loop start up to the wrapped position, all at offset 0. The wrap takes any playhead up to a beat past the end, not only `loop_cut`'s small overshoot. Loop 0–16 with 1/16 hi-hats and the playhead at 16.9 (or the loop end dragged left of the playhead): the hats at 0, 0.25, 0.5 and 0.75 sound together.

**Fix:** move `e0` back only by the overshoot `loop_cut` can leave (when `a0 - loop_start` is under a frame or two of beats); otherwise keep `e0 = a0`.

### - [x] 225. A device that panics every block panics hundreds of times a second, and nobody is told (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). A device that panics is switched off (`DevRt::faulted`) until it is switched off and on; the interface says so once per failure.
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Completed by #316: devices in rack chains are switched off too.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #343.
- **Verified:** 2026-12-04 15:43 UTC, by the test `an_instrument_failing_on_a_note_is_switched_off`
- **Reopened:** 2026-12-04 11:50 UTC: the review of the fixes in `7cc2736` found that devices inside rack chains are not switched off, see #316. The test `a_panicking_device_never_stops_the_audio` still passes for devices on a track.
- **Reopened:** 2026-12-04 14:34 UTC: a targeted review of `engine.rs` found that a panic in `deliver`, `modulate` and the other calls outside `process` does not switch the device off, see #343

`src/engine.rs:275`: `run_guarded` (the fix for #1) silences only that block. The device is not marked faulted, the default panic hook writes to stderr (a lock and allocation) on the audio and worker threads each time, and `DSP_PANICS` is never read. #1's fix asked for the track to be marked faulted and reported through `problems`; the comment saying the message "went to the log" is wrong, as no hook is installed. A routine that indexes out of range every block gives a silent track, piling dropouts and no explanation.

**Fix:** after a panic, mark the track or device faulted and skip it from then on; have the interface read `DSP_PANICS` and report it.

### - [x] 227. Device code outside the worker pool is still not guarded against panics (High)

- **Status:** Verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Every path that runs device code catches a panic: `run_devices` (one thread, the External Audio Effect's track, the workers), `run_effect` (returns and the Main track included) and the instrument call.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #343.
- **Verified:** 2026-12-04 15:43 UTC, by the test `a_panicking_device_never_stops_the_audio`, `an_instrument_failing_on_a_note_is_switched_off`
- **Reopened:** 2026-12-04 14:34 UTC, still present in part (targeted review of `engine.rs`): device code run directly in `render_chunk` is outside every `catch_unwind`: the MIDI-effect pass (`apply_midi_rack`, `midi_fx_timed_apply`, `midi_fx_apply`, `cc_control_msgs`, `src/engine.rs:3031`-3072), `mpe_shape` (3166), automation's `set_param` through `apply_device_auto` (3111, 3147, 3269) and `transport_to` on return and Main devices (3240, 3262). A panic there, for example in an automated `set_param` or an Arpeggiator, still stops the audio. Fix: wrap those steps and the return and Main device loops in `catch_unwind`, and switch the failing device off with `fault`.

`src/engine.rs:3123`: #1 is marked fixed ("caught on the workers and the audio thread"), but the single-thread path (`run_devices` when not parallel), External Audio Effect tracks (`here`), the returns and the Main track run device code without `catch_unwind`. With threads set to 1, or a panicking device on a return, the panic unwinds through the audio callback and the audio stops.

**Fix:** wrap those `run_devices`/`run_effect` calls the same way as `Pool::run`.

### - [x] 316. A device inside a rack chain that panics is never switched off (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Each device in a rack chain runs with a panic caught: it is switched off (`fault`), skipped from then on, and the chain's buffer is always put back.
- **Verified:** 2026-12-04 12:23 UTC, by the test `a_panicking_device_never_stops_the_audio`

`src/engine.rs:4627`: the chain code (here, at :4634, and the nested rack at :4630) calls `process` without `catch_unwind`, so only the outer catch in `run_devices` catches a panic there. The device is never marked `faulted`: the whole track goes silent, `DSP_PANICS` rises every block, and the toast at `src/app.rs:7048` is shown again every frame. A panic in a nested rack also leaves `ch.buf` empty after `mem::take`, so later blocks panic on `ch.buf[0][i]` even if the first fault was a one-off. Example: an Instrument Rack whose synth panics in `process` silences the track for good and prints a few hundred panics a second from the audio thread. This is the part of #225 that the fix missed.

**Fix:** wrap each chain device's work in `catch_unwind` and call `fault(dv, ..)`; skip a device whose `dv.faulted` is set; put `ch.buf` back if a nested rack unwinds.

### - [x] 319. A slower tempo just past the loop end can still skip the loop's first note (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). `loop_cut` records that it stopped a block at the loop end (`Rt::cut_at_loop`), and the wrap after it plays from the loop start whatever the tempo now.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #330.
- **Verified:** 2026-12-04 15:43 UTC, by the test `the_loop_start_plays_when_the_tempo_drops_past_the_end`
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #330

`src/engine.rs:2652`: the new 2-frame limit (#221) uses this block's beats-per-frame, but `loop_cut` sized the overshoot with the previous block's tempo. Not confirmed by running it: `render_chunk` reads the tempo lane at the beat already past the loop end before it wraps, so if the tempo there is under about half the loop's tempo, the overshoot can exceed `2*bpf`, `e0` stays at `a0` and the note on the loop's first beat is skipped (#17 again). Example: an arrangement loop over a 160 BPM section with tempo automation dropping to 70 BPM right after the loop end.

**Fix:** have `loop_cut` record that it cut at the loop end and test that flag here, or compare against the beats-per-frame `loop_cut` used.

### - [ ] 330. The fix for #319 never takes effect: the loop-end flag is cleared before the wrap (Medium)

- **Status:** Fixed in part, see #353
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (`src/engine.rs:2698`, targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The flag is taken only by the block that wraps (and cleared when stopped); the new test, with a tempo lane dropping from 233 to 60 BPM after the loop end, fails without this fix.
- **Reopened:** 2026-12-04 18:59 UTC: the review of the fixes in `d4ce62c` found the fix incomplete, see #353

`src/engine.rs:2616`: `render` calls `loop_cut`, which sets `cut_at_loop`, and then `render_chunk` for that same cut block, and `render_chunk` clears the flag with `std::mem::take` (line 2698) although that block has not wrapped yet. The next block, the one that wraps, starts at or past the loop end, so `loop_cut` returns early without setting the flag and `from_cut` is always false. Example: an arrangement loop over a 160 BPM section with tempo automation dropping to 70 BPM right after the loop end still skips the loop's first note (#17, #319).

**Fix:** take the flag only when the block wraps (`let from_cut = wrapped && std::mem::take(&mut self.cut_at_loop)`), or set it after `render_chunk` returns; add a test with a tempo lane that drops below half the tempo after the loop end.

### - [x] 332. A playing clip stops when a copy with the same id is added before it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Clips dropped from the library get a new id each time; `sync_with` keeps a playing clip that was renumbered when its row still holds the same clip.

`src/engine.rs:2130`: `Rt::sync` now follows a playing clip by id, and `Song::unique_clip_ids` keeps an id on its first occurrence in track and slot order and renumbers later ones, so when a copy lands earlier, the clip that is playing gets the new id. Dropping a browser clip is one way in (`src/app.rs:3100`-3126): `lib_clips[i]` is cloned with the same id on every drop. Example: drop library clip X on track 3 and launch it, then drop X on track 1: track 3's clip is renumbered, `sync` cannot find it, and it stops. Dropped on the same track above it, the play state moves to the new copy instead.

**Fix:** give every clip placed from the library (and any other copying path) a `new_clip_id()`; also make `sync` fall back to the old slot when the clip there is unchanged, or make `unique_clip_ids` keep ids on clips already in the Set.

### - [x] 338. Syncing the engine searches the old track list once per track, under the lock (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Re-checked:** 2026-12-04 14:34 UTC, still present (targeted review of `engine.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Each old track is looked for at its own place first (one list made per sync).

`src/engine.rs:2127`: `Rt::sync_with` searches `old_song.all_tracks()` linearly for each track, which grows with the square of the track count, and it runs under the engine lock on every sync, which is every frame of a knob drag. Example: a Set with hundreds of tracks does tracks² uid comparisons per frame while holding the audio lock.

**Fix:** try the same index first, or build a uid-to-index map once outside the per-track loop, ideally before the lock is taken, in `sync_song`.

### - [x] 343. An instrument that panics on a note or a modulator update is never switched off (Medium)

- **Status:** Verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Note delivery, note expression, the transport and modulator updates run inside the per-device guard (on tracks and in rack chains); a failure switches the device off.
- **Verified:** 2026-12-04 15:43 UTC, by the test `an_instrument_failing_on_a_note_is_switched_off`

`src/engine.rs:4303`: only `process` is inside the per-device `catch_unwind`. `deliver` (note on and off, controllers), `note_expression_id`, `transport_to` and `modulate` are caught only by the outer guard in `run_devices`, which never sets `faulted`. Example: a synth that panics in `note_on` silences the whole track on every block with a note, and `DSP_PANICS` keeps rising for as long as notes play, which is what #225 meant to end.

**Fix:** put `deliver`, `note_expression_id` and `transport_to` inside the same per-device `catch_unwind` and call `fault(d, ..)` on failure; do the same for `modulate` and the rack-chain `deliver` in `process_rack`.

### - [x] 344. Switching off a crashed device can crash the interface (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). `reset` and `all_notes_off` on a failed device run with a panic caught; if either fails again, the device stays switched off.

`src/engine.rs:3979`: `sync_devices` calls `dr.plugin.reset()` (and then `all_notes_off()`) on a faulted device on the interface thread, under the engine lock, with no `catch_unwind`, and that device is already known to panic. Example: a device whose state was damaged by its own panic panics again in `reset()` when the person switches it off to retry it; the interface thread panics while holding the engine lock, and AbleCraft goes down.

**Fix:** wrap `reset()` and `all_notes_off()` in `catch_unwind`; if either panics, keep `faulted` set, or drop the instance and make a new one.

### - [x] 346. After the output device changes rate, the Groove Pool is applied twice (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The engine's grooved copy keeps no Groove Pool, so grooving it again when the output's rate changes changes nothing.

`src/engine.rs:5154`: `open` rebuilds the engine from `(*rt.song).clone()`, which is already the grooved copy, and `Rt::new` grooves it again; the tempo that the tempo lane or the follower moved to is baked in too. Example: a Set with swing on its clips is playing when the output changes from 44.1 to 48 kHz: the notes get the swing twice and sound late until the next edit syncs the engine again.

**Fix:** rebuild from the plain Set (keep it in `Rt`, or have the caller pass it), not from `rt.song`.

### - [ ] 345. A crashed device still counts its latency, so its track is out of time (Low)

- **Status:** Fixed in part, see #358
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). A device switched off by a failure counts no latency, as an off device.
- **Reopened:** 2026-12-04 18:59 UTC: the review of the fixes in `d4ce62c` found the fix incomplete, see #358

`src/engine.rs:2122`: after `fault` switches a device off, its sound passes through with no delay, but `chain_devs_latency` and `dev_latency` in `pdc_for` still count its latency. Example: a lookahead limiter with 5 ms of latency panics on a track; from then on that track arrives 5 ms early against the rest of the Set.

**Fix:** count a faulted device's latency as 0, as an off device is counted, so the waits are worked out again.

### - [x] 350. Play can start a clip that was deactivated while the transport was stopped (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Play doesn't resume a clip that was deactivated meanwhile.

`src/engine.rs:2394`: `play()` turns `tr.resume` into a playing clip without the `!c.active` check `launch` makes, and `sync` follows the resume row by id without checking it either. Example: a clip plays, the transport stops, the person deactivates the clip and presses Play: the clip is silent, but Session View shows it playing, the track leaves the arrangement, and its follow action launches the next clip.

**Fix:** skip a resume slot whose clip is not `active`.

### - [ ] 353. The loop-end flag can outlive its block and fire a burst of notes on a later wrap (Medium)

- **Status:** Open
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)

`src/engine.rs:2722`: since the fix for #330, `cut_at_loop` is taken only by a block that wraps and cleared only on stop; `locate()` and turning the loop off do not clear it. A later wrap that `loop_cut` did not cause then still sees `from_cut`, sets `e0` to `loop_start`, and plays every note from the loop start up to the playhead at once (#221 again). Example: a cut falls exactly at the end of an audio callback, so the flag stays set; before the next callback the person clicks the ruler half a beat past the loop end, and the loop's first half beat of notes sounds together.

**Fix:** clear `cut_at_loop` in `locate()` and in any block that does not wrap, or keep the cut's beat and check that `a0` matches it.

### - [ ] 355. A different clip with the same name, length and note count takes over the playing one mid-clip (Low)

- **Status:** Open
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)

`src/engine.rs:2148`: the `same_here` fallback (for #332) treats a clip as the same when its name, length, note count and audio path match, not its notes. Pasting or dropping a different clip with matching details onto the playing slot keeps the track playing from the old position instead of stopping, and `tr.held` is not cleared, so the old clip's held notes keep sounding. Example: "Clip" (4 bars, 16 notes) plays in slot 2 and another "Clip" (4 bars, 16 notes, other pitches) is pasted there.

**Fix:** compare the notes or a content hash, or use the fallback only for clips `Song::unique_clip_ids` renumbered, e.g. by passing its old-to-new id map to `sync`.

### - [ ] 357. A device whose `reset()` keeps panicking is retried on every edit, uncounted (Low)

- **Status:** Open
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)

`src/engine.rs:4002`: while a faulted device is switched off, `faulted` stays set, so every later `sync_devices` (each edit, on the interface thread, under the engine lock) calls `reset()` again inside `catch_unwind`. Each panic runs the panic hook and logs, and `DSP_PANICS` is not counted, so the person is never told. Example: a plug-in that panics in both `process` and `reset` re-panics on every edit while the screen shows it as merely off.

**Fix:** after one failed retry, don't retry until the device is switched on and off again (e.g. a `retried` flag), and count the panic.

### - [ ] 358. A crashed rack keeps running while Delay Compensation counts it as 0 (Low)

- **Status:** Open
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)

`src/engine.rs:861`: `dev_latency` now returns 0 for a faulted device (#345), but `run_devices_tuned` (near line 4303) still calls `process_rack` for a rack whenever `d.on`, without checking `d.faulted`. Example: a rack with a lookahead device in one chain faults in `transport_to`; its sound still comes out delayed, but its track is no longer compensated, so it plays late.

**Fix:** pass the sound through instead of calling `process_rack` when `d.faulted`, or keep counting a rack's latency while it still runs.
