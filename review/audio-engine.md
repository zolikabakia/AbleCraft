# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(138).md`](../ISSUES(138).md).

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

### - [x] 1736. A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 02:21 UTC, commit `24f7a6c8f` (The person's question about plug-ins and Delay Compensation)
- **Fixed:** 2027-01-01 11:34 UTC. A hosted plug-in gets its saved patch before it is activated, so its latency is the patch's: when a Set is opened, in an export, and when the sound card changes its rate (the patch went in afterwards there too). A plug-in that asks for a restart gets it from the window's next frame, outside the audio thread and with the engine's lock free (`src/engine/restart.rs`): meanwhile its part is silent and holds the sound up as before, and the controls, notes and pedal that come are passed on after; held keys are struck again, and the new waits and their room are there with its next block. Another patch (Reset to Defaults, Undo, Redo) is loaded the same way, and activates it again only when its latency changes. Many requests are one restart, and two of one plug-in are 0.2 s apart. In an export it is restarted along the way and the file stays in place. A CLAP plug-in that first asks for a call on the main thread gets it without its window open. VST3: of its restart flags, new buses, a reload and another MIDI mapping are only read on activation and were missed the same way; they restart it now. A new latency alone is read while it runs, as before, and parameter titles and values need no restart
- **Fixed again:** 2027-01-02 08:53 UTC. Third round: on macOS the first lock of a `Mutex` asks for memory (std makes its pthread lock then), and the first to lock what a plug-in is told while it is away was the audio callback. Every lock the audio thread can be the first to take is now locked once where it is made (`par::ready`): the engine's own, its list of problems, the resting plug-in's, the Convolution Reverb's, the FFT's scratch, and in both plug-in hosts the parameter edits and VST3's event list. Looked at and left: the timers and file handles of a plug-in's window and VST3's messages and streams, which only the interface's thread takes
- **To verify:** `engine::restart::tests` (nine), `app::patch_tests::a_latency_follows_the_settings`, and the hosts' own tests with a CLAP plug-in made for them, which Build on GitHub now runs too: `cargo test -p soundcraft-clap-host -p soundcraft-vst3-host` (`plugin::tests::a_latency_that_comes_with_the_state_is_read`, `a_restart_asked_for_while_playing_is_seen_and_answered_once`, `a_restart_asked_for_on_the_main_thread_is_seen`, `held_keys_sound_again_after_a_restart`; VST3's flags in `ffi::tests`). With a real plug-in: docs/TRY-OUTS.md; for the last fix: GitHub's tests on both Macs (`engine::restart::tests::what_comes_while_a_plug_in_is_away_reaches_it_after`, `convo::tests::old_partitions_are_never_freed_on_the_audio_thread`, now with no allocation allowed at all), and `par::tests::the_audio_threads_locks_are_ready`, which goes by the source text on every system

`vendor/soundcraft-clap-host/src/plugin.rs:265`: The host reads the plug-in's latency only in `prepare`, when it activates it. (1) `src/engine.rs:6880` calls `prepare` before `load_state` (6886), so a saved patch that changes the latency is counted with the latency of the plug-in's defaults; a patch given later (`patch_no`, Undo, Reset to Defaults) likewise. (2) When a plug-in changes its latency while loaded, it asks for a restart (`request_restart`) and reports `latency.changed` while it is activated again. `src/ffi/host.rs:79` and `:126` only set `restart` and `latency_changed`, and nothing ever reads either, so the restart never happens. A change of its ports asked for the same way is missed too. VST3 is right for latency (`latency_changed` is read in `process`), but `restart_requested`, set for every other kind of restart, is never read there either. Found by reading, not tried with a real plug-in. Example: A CLAP look-ahead limiter on the drum track reports 0 samples by default and 480 with look-ahead on. Switch look-ahead on: the plug-in asks for a restart, AbleCraft ignores it, and depending on the plug-in either its look-ahead doesn't start or the drums play 10 ms behind the other tracks. Save and reopen the Set: the delay is read before the saved state is loaded, so it still counts as 0, and an export has the same fault.

**Fix:** Give a hosted plug-in its saved state before it is activated, or activate it again after `load_state`; and act on a pending restart off the audio thread: stop processing, deactivate, activate, read the latency and ports, and hand it back at a sync, with the delay lines' room reserved as for any latency that rises (#586, #592). Keep its sounding notes and its state. Check whether VST3's other restart flags (I/O, reload, parameter titles) need the same. Test it with the stand-in plug-in: a latency that comes with its state, and one that changes with a control and asks for a restart.

### - [ ] 1738. An audio take begun within Delay Compensation's wait after the loop wraps, or after a move of the playhead, leaves out what was played to the sound from before it, while the MIDI take keeps it (said in the fix of #1506) (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Checked:** 2027-01-01 08:14 UTC. The code stays. A take lies in the Arrangement as one straight clip, so it can't begin in the pass before the wrap and go on at the loop's start, and a pass of its own of a few hundredths of a second would add a take lane to every recording begun there. The recording chapter (docs/08-recording.md) says it now: with Delay Compensation's wait, begin an audio take a moment after the loop comes round or the playhead is moved.

`src/engine.rs:5640`: Example: A track is at -100 ms, the loop is beats 0 to 2 at 120 BPM. Record is pressed 50 ms after the wrap and a hit is played on beat 1.9 as heard: the note of the same moment is recorded, the audio hit is not.

**Fix:** For a loop wrap, begin the take before the loop's start by that much, or begin it at the loop's end as a pass of its own; else say it in the docs.

### - [x] 1876. A note held across a cut can still go silent in a looped song whose tempo lane is much faster at the loop's end than at its start (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-01 11:58 UTC. In the Arrangement a note's end is counted from where the block really begins, the hair past the loop's start the wrap leaves (`play_part`, `emit_notes`), and so is that of a note Chase brings in (`chase_notes`). Looked at the session clips' notes too: they don't wrap by blocks, nothing to change.
- **To verify:** `held_tests::a_note_across_a_cut_sounds_on_where_the_loop_slows_down` (160 cuts, three passes, tempos rising, falling and steady, loops from the note's start and from inside it)

`src/engine.rs:5027`: In the first block after the wrap, chased notes are timed from `e0` (the loop's start) but `tr.held[i].1 -= span` counts from `a0`, a hair later, so they end that hair late; at a much slower tempo the hair is more than the 2.5 frames `chase_notes` allows. Example: A note over beats 0-8, split at beat 1, loop 0-4, tempo lane from 60 up to 180 BPM: 171 of 2,560 rounds tried at random cuts were silent after the cut. None were at one tempo, on a slope from about 110 to 130, or with a step from 90 to 140.

**Fix:** Take the `a0 - e0` of that block off the held notes too.

### - [x] 1877. `tape_at` looks each of its pieces up on the tempo lane through `secs_between`, which searches the lane from its start each time, so with a tempo lane of many points beginning in the middle of an unwarped clip costs more than before #1739 and #1751 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-01 11:58 UTC. `AutoLane::value_at` finds its place by halving instead of from the first point on; every reader of a lane has it (tempo, Transposition, mixer and device lanes, clip envelopes). The values are the same, steps of two points on one beat included.
- **To verify:** `held_tests::a_long_tempo_lane_isnt_gone_through_for_each_piece`

`src/engine.rs:8296`: Example: Measured in the test build: 1,000 tempo points and 1,000 Transposition points take 0.69 ms at 64 beats (0.37 ms before) and 3.1 ms at 400 beats (0.53 ms before), where a 64-frame block has 1.3 ms. With few tempo points it is faster than before.

**Fix:** Walk the tempo lane's points along with the envelope's.

### - [x] 1878. Seen by reading, not run: where two modulators move one macro-mapped control, one before the rack and one after it, `process_rack` takes the first entry it finds (this block's, so only the one before) and the other's movement is lost (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-01 11:58 UTC. Each modulated control's movement is kept apart for the modulators before the device and those after it; what the ones after moved in the block before is added to the ones before, in `modulate` (every device on the track, in a rack or not: with a modulator on each side only the one before was heard there too) and in `process_rack` (under a macro).
- **To verify:** `interface_tests::modulators_on_both_sides_of_a_rack_add_up`, `interface_tests::a_modulator_moves_what_a_macro_has`

`src/engine.rs:8032`: Example: An LFO before a rack and an envelope follower after it are both mapped to a filter's Frequency that Macro 1 has too: only the LFO is heard.

**Fix:** Add what the modulators after the rack moved in the block before.
