# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(49).md`](../ISSUES(49).md).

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

### - [ ] 1506. With a negative Track Delay in the Set, the metronome runs ahead of the music (Medium)

- **Status:** Fixed in part
- **Validation 2026-12-31 (separate reviewer), partial:** The click now waits with the music: the named test fails with the wait taken off the click and with no wait at all. But the finding's last point, recordings out of step, is not solved: `place_audio_takes` and `place_slot_take` (src/app.rs:7963, 7882) do not take the wait off a take. With one track at -100 ms, a take played exactly to the click plays back 100 ms after the other tracks; before the fix it landed with them. Fix: count the Delay Compensation total that was in force while recording (`pdc_total`) as part of the take's latency, in both places, and add a test.
- **Validation 2026-12-31 (separate reviewer), broken:** The click and takes begun with the transport, in a count-in, a punch, a loop or a slot are right (672 cases tried; the tests fail with the wait not taken off, or the click not waiting). But the fix brings in a loss: an audio take begun by pressing Record while the song already plays loses the first stretch that was played, as long as the wait. With a track at -100 ms, Record pressed as beat 1.9 is heard: the take starts at beat 2.10 and the hit played on beat 2 is not in it nor in its file, while the MIDI note of the same moment is recorded; before the fix the hit was kept, only late. Cause: `Take::heard_after` (src/engine.rs:1571) always leaves out the first `pdc.total` frames of the input and the take's start stays the transport's place (src/engine.rs:4946). Fix: when the transport has already played on for at least the wait without a jump, begin the take at the place heard (`Rt::heard().beat`) and leave nothing out (lag set, skip 0); leave out only what lies before the transport's own start, the count-in's end or the slot's launch step. Add this case to `takes_land_where_they_were_played`
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The wait for an early track is part of Delay Compensation's total, which the click already waits for (see #1505)
- **Fixed again:** 2026-12-31 12:20 UTC. A take leaves out as much of its beginning as Delay Compensation makes everything wait while it records (`Take::heard_after`), so it lies where it was played; a wait that changes in the middle moves only what comes after. Notes, the pads and keys held at the start, and Capture MIDI go by the place that is heard (`Rt::heard`). With no wait everything lands as before
- **To verify:** `engine::track_delay_tests::the_click_waits_for_an_early_track`; for the rest: `app::recording_tests::takes_land_where_they_were_played` (audio and MIDI, Arrangement and slot, looped too; no delay, a negative and a positive one, a latent device, and both), `app::recording_tests::a_wait_that_changes_leaves_the_take_in_step`, `engine::playback_tests::the_place_heard_is_the_wait_behind`, `engine::playback_tests::knowing_what_is_heard_asks_for_no_memory`

`src/engine.rs:5159`: The other tracks wait for the early one (`delay_samples`), but the click waits only `pdc.total`, which doesn't include that wait. Example: One track is set to -100 ms Track Delay and the metronome is on. Every track at 0 ms plays 100 ms late, while the click plays on time, so all of them sound 100 ms behind the beat and a performer following the click records out of step with what they hear.

**Fix:** Add the Set's Track Delay wait to `click_lag`, and to the line's reserved room.
