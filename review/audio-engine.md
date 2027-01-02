# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(114).md`](../ISSUES(114).md).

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
- **Validation 2027-01-02 (separate reviewer), partial:** The main part is proven: the latency of a saved patch counts when a Set opens, in an export and at a new rate; a restart asked for while playing is carried out off the audio thread with the lock free, requests are gathered, notes, pedal and controls are passed on, and an export stays in place. Each of the named tests failed with its part taken out (loading before activating, the frame's call, the restart in an export, moving the file back, the passing on, the gap between restarts, the restart for a patch, held keys, the main-thread call, VST3's flags). A try-out with a thread playing while the plug-in was changed, moved, copied, deleted and undone 1,500 times had no hang, crash or lost request. Still wrong: src/engine/restart.rs `take_latencies` makes room in the delay lines only when more is needed than was ever reserved (`need + CHUNK > self.lag_room`), but a track added since, while the latency was low, has less room than `lag_room` says, so the block after the restart asks for memory on the audio thread. Shown: plug-in at 4,000 samples, down to 0, a track added, up to 2,400: 3 allocations in the next block, none when the room is made first. Fix: call `reserve_lag_room` with the larger of need + CHUNK and `lag_room` whenever need is above 0 (or have each sync that adds tracks, chains or devices give them `lag_room`), and test that order with the allocation counter. No real plug-in was tried.
- **Found:** 2027-01-01 02:21 UTC, commit `24f7a6c8f` (The person's question about plug-ins and Delay Compensation)
- **Fixed:** 2027-01-01 11:34 UTC. A hosted plug-in gets its saved patch before it is activated, so its latency is the patch's: when a Set is opened, in an export, and when the sound card changes its rate (the patch went in afterwards there too). A plug-in that asks for a restart gets it from the window's next frame, outside the audio thread and with the engine's lock free (`src/engine/restart.rs`): meanwhile its part is silent and holds the sound up as before, and the controls, notes and pedal that come are passed on after; held keys are struck again, and the new waits and their room are there with its next block. Another patch (Reset to Defaults, Undo, Redo) is loaded the same way, and activates it again only when its latency changes. Many requests are one restart, and two of one plug-in are 0.2 s apart. In an export it is restarted along the way and the file stays in place. A CLAP plug-in that first asks for a call on the main thread gets it without its window open. VST3: of its restart flags, new buses, a reload and another MIDI mapping are only read on activation and were missed the same way; they restart it now. A new latency alone is read while it runs, as before, and parameter titles and values need no restart
- **Fixed again:** 2027-01-02 08:53 UTC. Third round: on macOS the first lock of a `Mutex` asks for memory (std makes its pthread lock then), and the first to lock what a plug-in is told while it is away was the audio callback. Every lock the audio thread can be the first to take is now locked once where it is made (`par::ready`): the engine's own, its list of problems, the resting plug-in's, the Convolution Reverb's, the FFT's scratch, and in both plug-in hosts the parameter edits and VST3's event list. Looked at and left: the timers and file handles of a plug-in's window and VST3's messages and streams, which only the interface's thread takes
- **Fixed again:** 2027-01-02 11:04 UTC. Fourth round: the room noted for the delay lines is what every line has (`Rt::lag_room`): each sync notes it anew, so what was added while the latency was low no longer counts as having what the others were given before, and a latency that rises - by a restart, or by itself - gets its room first, off the audio thread. Looked for the same in the other lines: those between two returns got theirs only at a sync, so a restart or a latency rising by itself asked for memory there too; they get it with the others now. Without any wait no room is asked for at all
- **To verify:** `engine::restart::tests` (nine), `app::patch_tests::a_latency_follows_the_settings`, and the hosts' own tests with a CLAP plug-in made for them, which Build on GitHub now runs too: `cargo test -p soundcraft-clap-host -p soundcraft-vst3-host` (`plugin::tests::a_latency_that_comes_with_the_state_is_read`, `a_restart_asked_for_while_playing_is_seen_and_answered_once`, `a_restart_asked_for_on_the_main_thread_is_seen`, `held_keys_sound_again_after_a_restart`; VST3's flags in `ffi::tests`). With a real plug-in: docs/TRY-OUTS.md; for the last fix: GitHub's tests on both Macs (`engine::restart::tests::what_comes_while_a_plug_in_is_away_reaches_it_after`, `convo::tests::old_partitions_are_never_freed_on_the_audio_thread`, now with no allocation allowed at all), and `par::tests::the_audio_threads_locks_are_ready`, which goes by the source text on every system; for the last fix: `engine::restart::tests::what_was_added_meanwhile_has_room_for_a_latency_that_comes_back`, with the allocation counter: 4,000 samples, none, a track with a rack and a sidechain added and one return sent on to another, then 2,400, by a restart and by itself

`vendor/soundcraft-clap-host/src/plugin.rs:265`: The host reads the plug-in's latency only in `prepare`, when it activates it. (1) `src/engine.rs:6880` calls `prepare` before `load_state` (6886), so a saved patch that changes the latency is counted with the latency of the plug-in's defaults; a patch given later (`patch_no`, Undo, Reset to Defaults) likewise. (2) When a plug-in changes its latency while loaded, it asks for a restart (`request_restart`) and reports `latency.changed` while it is activated again. `src/ffi/host.rs:79` and `:126` only set `restart` and `latency_changed`, and nothing ever reads either, so the restart never happens. A change of its ports asked for the same way is missed too. VST3 is right for latency (`latency_changed` is read in `process`), but `restart_requested`, set for every other kind of restart, is never read there either. Found by reading, not tried with a real plug-in. Example: A CLAP look-ahead limiter on the drum track reports 0 samples by default and 480 with look-ahead on. Switch look-ahead on: the plug-in asks for a restart, AbleCraft ignores it, and depending on the plug-in either its look-ahead doesn't start or the drums play 10 ms behind the other tracks. Save and reopen the Set: the delay is read before the saved state is loaded, so it still counts as 0, and an export has the same fault.

**Fix:** Give a hosted plug-in its saved state before it is activated, or activate it again after `load_state`; and act on a pending restart off the audio thread: stop processing, deactivate, activate, read the latency and ports, and hand it back at a sync, with the delay lines' room reserved as for any latency that rises (#586, #592). Keep its sounding notes and its state. Check whether VST3's other restart flags (I/O, reload, parameter titles) need the same. Test it with the stand-in plug-in: a latency that comes with its state, and one that changes with a control and asks for a restart.

### - [ ] 1738. An audio take begun within Delay Compensation's wait after the loop wraps, or after a move of the playhead, leaves out what was played to the sound from before it, while the MIDI take keeps it (said in the fix of #1506) (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Checked:** 2027-01-01 08:14 UTC. The code stays. A take lies in the Arrangement as one straight clip, so it can't begin in the pass before the wrap and go on at the loop's start, and a pass of its own of a few hundredths of a second would add a take lane to every recording begun there. The recording chapter (docs/08-recording.md) says it now: with Delay Compensation's wait, begin an audio take a moment after the loop comes round or the playhead is moved.

`src/engine.rs:5640`: Example: A track is at -100 ms, the loop is beats 0 to 2 at 120 BPM. Record is pressed 50 ms after the wrap and a hit is played on beat 1.9 as heard: the note of the same moment is recorded, the audio hit is not.

**Fix:** For a loop wrap, begin the take before the loop's start by that much, or begin it at the loop's end as a pass of its own; else say it in the docs.

### - [x] 1899. An export is moved out of place when a latency changes along the way without a restart: `take_rendered` corrects for it only when `restart_offline` started a plug-in again (`moved_from`) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:04 UTC. Every change of Delay Compensation's wait while a render goes on is noted where it happened, to the block, whatever made it, and what follows is moved by the difference (`Rt::moves`, `take_rendered`): a device whose latency is a control, a VST3 plug-in that reports a new one while it plays, a restart as before. Every render that lines its file up goes through it: exports, each track's file, Freeze and Bounce
- **To verify:** `engine::restart::tests::a_latency_that_moves_during_an_export_keeps_the_file_in_place` (the Saturating Limiter's Lookahead automated on and off, on a track, on a return and beside a plug-in that is started again; the mix and a track's own file), with `a_request_during_an_export_keeps_the_file_in_place`

`src/engine.rs:9464`: AbleCraft's own devices whose latency is a control (Saturating Limiter's Lookahead) do this, and by reading a VST3 plug-in that reports a new latency while it plays. Was so before. Example: Shown: Lookahead automated from off to on at beat 2 of an export at 48 kHz: everything after lies 144 samples (3 ms) late in the file, in every track.

**Fix:** Compare `pdc_total` before and after each rendered block whatever changed it, and move the sound by the difference.
