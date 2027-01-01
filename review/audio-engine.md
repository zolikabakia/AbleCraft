# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

### - [x] 21. The output waits on a lock shared with the input callback (Medium)
- **Note:** Validation 2026-12-23 (separate reviewer): no failing-without-fix test is possible: the fix replaced the `Mutex<VecDeque>` with `InputRing` (atomics only), and the input push and output pull take no lock, so no small revert brings the old wait back. Needs a try-out under load, or acceptance from reading.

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

### - [x] 1052. Sound card input never comes back after its device is unplugged (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Test `engine::audio_problem_tests::missing_audio_devices_are_reported` fails without the closing of a lost input, but nothing shows it opening again: the try every 3 seconds (src/app.rs:7181) can be taken out with the whole suite passing. It needs the try-out with a USB microphone unplugged and plugged in again, or a test of the retry rule.
- **Validation 2026-12-30 (separate reviewer), unproven:** The closing of a lost input (`engine::audio_problem_tests::missing_audio_devices_are_reported`) and the try every 3 seconds (`app::app_tests::a_lost_input_is_tried_again`) are each checked to fail with their part taken out, but both use stand-ins: that the system reports an unplugged microphone as an error `stream_gone` knows, and that the real input opens again, was only read. Needs the 1052 try-out in docs/TRY-OUTS.md: unplug a USB microphone, plug it in again and record.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. An input stream that ends is flagged and closed in `take_problems`, as an output is, so the app opens the input again; one that can't be opened is tried again every 3 seconds, said once. 2026-12-30 16:56 UTC: A test of the try every 3 seconds, with a stand-in for the input.
- **To verify:** `engine::audio_problem_tests::missing_audio_devices_are_reported`, `app::app_tests::a_lost_input_is_tried_again`; the try-out with a USB microphone in docs/TRY-OUTS.md

`src/engine.rs:6847`: The input stream's error handler only adds a message, so `input_stream` stays set and `input_open()` keeps saying true. `audio_input_tick` therefore never opens it again; the output has `output_lost` for this. Example: An armed audio track records from a USB microphone, which is unplugged and plugged in again. The input stays dead, and every later take is silent or empty until the track is disarmed so that the input closes, or the input is chosen again in Settings.

**Fix:** Flag a lost input in the handler, drop `input_stream` in `take_problems` and let the app reopen it.

### - [x] 1334. On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** Test `engine::playback_tests::a_sound_card_is_opened_as_it_can_be` shows that the default channel count and a playable format are chosen (checked to fail with that rule taken out), and by reading both `open` and `start_input` use it. The test calls `stream_config` itself: no card was opened. Needs a try-out with such a card on Linux (row in docs/TRY-OUTS.md).
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `stream_config` picks the setup: as many channels as the default has, else the default itself, converted
- **To verify:** `playback_tests::a_sound_card_is_opened_as_it_can_be`; docs/TRY-OUTS.md has a row for a real card on Linux

`src/engine.rs:7266`: `at_rate` takes the first supported format that matches, and cpal's ALSA list runs from the fewest channels up, so it picks a one-channel setup and `push` copies it to both sides. Its last resort (`at_rate(None)`) can likewise pick an 8-bit format that the `match` below refuses, though the default format with conversion would work. Example: The output card runs at 44.1 kHz only, and the input's default is stereo at 48 kHz but it also offers 1 to 2 channels at 44.1 kHz. The input opens with one channel, so a stereo recording has the same sound left and right.

**Fix:** Among the matching formats, ask for the default's channel count and a sample format the `match` handles, and otherwise keep the default.

### - [x] 1335. On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** Test `engine::playback_tests::a_sound_card_is_opened_as_it_can_be` shows that 24-bit, 32-bit unsigned, 8-bit and 64-bit formats are chosen and converted there and back (checked to fail with that rule taken out), and by reading both `open` and `start_input` use it. The test calls `stream_config` itself: no card was opened. Needs a try-out with such a card on Linux (row in docs/TRY-OUTS.md).
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. 24-bit, 32-bit unsigned and 8-bit formats are played and recorded, input and output from one list (`FORMATS`, `with_format`); a default outside it gives way to the best format the card has
- **To verify:** `playback_tests::a_sound_card_is_opened_as_it_can_be` (each format there and back too); docs/TRY-OUTS.md has a row for a real card on Linux

`src/engine.rs:7590`: The input also refuses F64, which the output takes. Example: Pick an ALSA hardware output that offers S16 and S24_LE but not S32 or float. The default comes back as I24, `open` fails with 'unsupported sample format', and AbleCraft says to connect speakers and retries every 3 seconds, although 16-bit would have played.

**Fix:** Handle `cpal::I24` (and F64 on the input), or choose the best supported format among those handled.

### - [ ] 1736. A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened (Medium)

- **Status:** Open
- **Found:** 2027-01-01 02:21 UTC, commit `24f7a6c8f` (The person's question about plug-ins and Delay Compensation)

`vendor/soundcraft-clap-host/src/plugin.rs:265`: The host reads the plug-in's latency only in `prepare`, when it activates it. (1) `src/engine.rs:6880` calls `prepare` before `load_state` (6886), so a saved patch that changes the latency is counted with the latency of the plug-in's defaults; a patch given later (`patch_no`, Undo, Reset to Defaults) likewise. (2) When a plug-in changes its latency while loaded, it asks for a restart (`request_restart`) and reports `latency.changed` while it is activated again. `src/ffi/host.rs:79` and `:126` only set `restart` and `latency_changed`, and nothing ever reads either, so the restart never happens. A change of its ports asked for the same way is missed too. VST3 is right for latency (`latency_changed` is read in `process`), but `restart_requested`, set for every other kind of restart, is never read there either. Found by reading, not tried with a real plug-in. Example: A CLAP look-ahead limiter on the drum track reports 0 samples by default and 480 with look-ahead on. Switch look-ahead on: the plug-in asks for a restart, AbleCraft ignores it, and depending on the plug-in either its look-ahead doesn't start or the drums play 10 ms behind the other tracks. Save and reopen the Set: the delay is read before the saved state is loaded, so it still counts as 0, and an export has the same fault.

**Fix:** Give a hosted plug-in its saved state before it is activated, or activate it again after `load_state`; and act on a pending restart off the audio thread: stop processing, deactivate, activate, read the latency and ports, and hand it back at a sync, with the delay lines' room reserved as for any latency that rises (#586, #592). Keep its sounding notes and its state. Check whether VST3's other restart flags (I/O, reload, parameter titles) need the same. Test it with the stand-in plug-in: a latency that comes with its state, and one that changes with a control and asks for a restart.

### - [ ] 1738. An audio take begun within Delay Compensation's wait after the loop wraps, or after a move of the playhead, leaves out what was played to the sound from before it, while the MIDI take keeps it (said in the fix of #1506) (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Checked:** 2027-01-01 08:14 UTC. The code stays. A take lies in the Arrangement as one straight clip, so it can't begin in the pass before the wrap and go on at the loop's start, and a pass of its own of a few hundredths of a second would add a take lane to every recording begun there. The recording chapter (docs/08-recording.md) says it now: with Delay Compensation's wait, begin an audio take a moment after the loop comes round or the playhead is moved.

`src/engine.rs:5640`: Example: A track is at -100 ms, the loop is beats 0 to 2 at 120 BPM. Record is pressed 50 ms after the wrap and a hit is played on beat 1.9 as heard: the note of the same moment is recorded, the audio hit is not.

**Fix:** For a loop wrap, begin the take before the loop's start by that much, or begin it at the loop's end as a pass of its own; else say it in the docs.

### - [x] 1739. `AudPos::wind_to` takes the mean of the Transposition envelope over the beats and multiplies it by all the seconds, which is right only at one tempo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-01 08:14 UTC. Where a clip with a moving Transposition begins in the middle is added up stretch by stretch with the time each took at the tempo it was played at (the tempo lane where it has points), instead of all at the tempo of the moment
- **To verify:** `engine::held_tests::a_pitch_envelope_keeps_its_place_as_the_tempo_changes`, `a_gliding_pitch_reads_on_from_where_it_is`

`src/engine.rs:8082`: Where the tempo changes inside the clip, playing from the middle reads another place in the sound than playing through. Example: An unwarped clip has its pitch step up 12 semitones at beat 10, where the tempo drops from 240 to 60 BPM. At beat 19 playing through is 20.5 s into the recording, playing from beat 18.5 is 17.1 s in.

**Fix:** Weigh each step by its own seconds (`Along::secs` from step to step).

### - [x] 1740. Older than these fixes: a return's send to a later return is taken after the return's own Delay Compensation wait, and the later return waits again, so that sound comes late by the slowest return's hold-up (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-01 08:14 UTC. A return that sends on to a later one is now timed as a group is for its tracks: the later return's own sends wait for it, and what it sends on goes before its own wait for the slowest return. Nothing changes where no return sends on, or none holds its sound back. Looked at the sends of tracks and groups (already in time) and at Main
- **To verify:** `engine::wait_tests::a_return_sends_on_in_time`

`src/engine.rs:5330`: Example: Return C has Spectral Blur (1,024 samples) or Track Delay -100 ms. Return A sends to Return B: A's sound through B comes 21 ms (or 100 ms) after everything else.

**Fix:** Work out the returns in order in `pdc_compute` (as tracks feeding tracks), with a wait for what goes on to a later return of its own.

### - [x] 1751. Starting, looping or moving the playhead in an unwarped audio clip with a detailed Transposition envelope can cause a dropout (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The envelope is followed from point to point once; a curved stretch is added up with its exact mean. At most 4,096 pieces are added up, whatever the length
- **To verify:** `engine::held_tests::a_long_pitch_envelope_is_walked_once`

`src/engine.rs:8081`: `AudPos::wind_to` adds the envelope up in as many as 2,048 steps in the audio callback, and each step's `clip_pitch` searches the envelope's points from the start and takes a `powf`. It runs again each time a clip begins or its loop comes round; it came in with #1581's fix. Example: An unwarped clip has a Transposition envelope of about 1,000 points, and the arrangement loop starts 32 or more beats into it. Each wrap does 2,048 x about 500 comparisons plus 2,048 powf calls, roughly a million operations (an estimate, not measured), inside one 64-frame block of 1.3 ms. Several such clips under the loop start multiply that, and the callback can miss its deadline at every wrap.

**Fix:** Walk the envelope's segments once (cost in points, not steps times points), or prepare the running sum when the Set syncs.

### - [x] 1752. A positive Track Delay does nothing to a track that plays a hardware synth through MIDI To, although a negative one works (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Notes for an outside synth wait for the track's own Track Delay too, when it is above 0
- **To verify:** `engine::wait_tests::hardware_waits_with_the_music` (+, - and no Track Delay)

`src/engine.rs:5150`: `out_wait` is `pdc.total` less the track's lead (`delay_samples(..).1`) and never adds its delay (`.0`), which is applied only to the track's audio in `post_stage`. The manual (docs/07-mixing-and-routing.md) says Track Delay shifts a track earlier or later. Example: A MIDI track has MIDI To 'Synth' and Track Delay +100 ms, to push a hardware part behind the beat. Its notes leave after `pdc.total` frames exactly as at 0 ms, so the synth plays on the beat and the control has no effect.

**Fix:** Add `delay_samples(t, self.sr).0` to `out_wait`, and add a case with a positive own delay to `hardware_waits_with_the_music`, which tests only 0 and negative ones.

### - [x] 1753. Effects and modulators that follow the song's position (Pump, synced Auto Filter, Stutter, synced LFO) move ahead of the sound on groups, returns, Main and tracks taking audio from another, whenever Delay Compensation makes that sound wait (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Each track's, return's and Main's devices are told the place, tempo and meter of the sound they get, held back by the wait it has had; the session clock with it. Hosted plug-ins are told the same. With no wait they are told what they were
- **To verify:** `engine::wait_tests::synced_effects_follow_the_sound_they_get`

`src/engine.rs:5320`: `run_devices` gets the transport's own place (`transport`, `c0`) for every track, here for returns and likewise at lines 5237 and 5361 and in the worker pool's `DevCtx`. #1583 moved only drawn automation to the place the sound is from. Example: Pump at 1/4 sits on Main and some track has Track Delay -100 ms, so the sound reaching Main is 100 ms behind the transport. Pump ducks at the transport's beat, 100 ms before the kick is heard, and has partly swelled back when the kick arrives. Without the Track Delay it ducks on the kick. An export has the same fault.

**Fix:** Give each of these a Transport, and the modulators a clock, read at `from.at(lag)` with the same lag `drive` uses (`pdc.ready`, `pdc.ret_ready`, `held`). Check first what hosted plug-ins should be told.

### - [x] 1754. A modulator mapped to a control inside a rack does nothing when that control is also mapped to one of the rack's macros (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The modulators' movement is added to the value of a rack's macro before it moves what it is mapped to. In each block a macro follows the modulators of the block before, as the device's own controls do
- **To verify:** `app::interface_tests::a_modulator_moves_what_a_macro_has`

`src/engine.rs:7817`: `process_rack` writes the macro's value to every mapped control at the start of each block, over the value `modulate` has just set there. #1615 made modulators reach devices inside racks but left this case out. Example: A rack holds a filter whose Frequency is mapped to Macro 1, and an LFO before the rack is mapped to the same Frequency. Each block `modulate` sets Frequency around its setting, then `process_rack` runs and sets it back to what Macro 1 says before the filter plays. The sweep is never heard. Unmapping the macro makes the LFO work.

**Fix:** Let the macro's value be the base the modulator moves around, for example by applying the macros before the modulators run and having `modulate` read the value in force for a macro-mapped control.

### - [x] 1756. Most timed MIDI effects ask for memory on the audio thread the first times they play, which the project's audio-thread rule in ISSUES(192).md forbids ('The audio thread never allocates') (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Each timed MIDI effect gets the room its lists need when it is made, off the audio thread (`MidiFxState::of`), the track's own lists with it. Echo and Bounce leave out copies there is no room for (8,192 waiting), and a track holds at most 256 live notes; one more isn't started, so none hangs
- **To verify:** `engine::playing_alloc_tests::midi_effects_have_their_room_before_they_play` (every MIDI effect at its busiest, clips and live keys, from the first note), `midi_effects_on_busy_chords_ask_for_no_memory`

`src/engine.rs:6893`: Only Bounce gets room for `MidiFxState::pending`; for Echo, Note Length, Strum, Humanize, Arpeggiator, Note Repeat and Latch, `pending`, `held`, `chord`, `latched`, `down`, `scratch` and the arpeggiator's lists start empty and grow in `midi_fx_timed_apply`. `TrackRt::live_held` (line 1412) likewise has room for 32 notes and is pushed to without a limit. Example: Put MIDI Echo with 8 repeats on a track and play a six-note chord. 48 echoes are pushed into a list with no room, which is reallocated several times inside the callback, and again at each denser chord. If the system allocator is busy on another thread, the block can come late and click. `midi_effects_on_busy_chords_ask_for_no_memory` may miss it if it counts only after a warm-up; check that test.

**Fix:** Reserve room for each kind's lists when the device is made, as is done for `echo_copies` and `taken`, and bound `live_held` or give it 128.
