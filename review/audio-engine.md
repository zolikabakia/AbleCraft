# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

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

### - [x] 1501. Deleting (or moving to another track or rack) a MIDI effect while it holds notes leaves those notes sounding until Stop (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A MIDI effect deleted, moved past another one, or gone with its rack lets go of the notes it holds as the new Set is taken (`let_go_of_gone`), and the note-offs reach the device after it with its next block. Looked at every MIDI effect that remembers notes (Latch, Chord, Scale, Arpeggiator, Repeat, Bounce, Echo, Length, Chance) and at MIDI effect racks
- **To verify:** `note_tests::a_midi_effect_that_goes_lets_its_notes_go`

`src/engine.rs:6257`: `sync_devices` puts the removed device aside without sending the note-offs it holds (`latched`, `pending`, `sounding`, `became`); `let_go` only runs for a device that is still in the chain but switched off. Example: MIDI Latch before a synth: play and release a chord, so Latch holds it. Delete Latch from the chain. The synth never gets the note-offs and the chord drones on. The same happens with Chord removed while a key is down: only the root's note-off arrives and the added chord tones hang.

**Fix:** When a sync drops or moves a MIDI effect, collect its note-offs (as `let_go` does, chains included) and give them to the track's next block, or let the following instruments' notes go.

### - [x] 1502. Adding or switching on a timed MIDI effect while a key or clip note is down makes that note hang (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. An effect that keeps the played notes to itself remembers which it took in; the note-off of any other goes on to the instrument. The notes the effects make have ids, so a Pitch put in after them can't strand one. Also MIDI Chance and racks whose zones didn't let the note in
- **To verify:** `note_tests::a_midi_effect_that_comes_lets_the_notes_down_end`

`src/engine.rs:5710`: `midi_fx_timed_apply` swallows note-offs whose note-on it never saw: Chance (line 2292) drops any pitch not in `down`, and the Arpeggiator, Note Repeat, Latch and Note Length drop them too. Example: Hold a key on a synth track and switch an Arpeggiator (or Chance, Latch, Note Length, Note Repeat) on, then release the key. The effect consumes the note-off, the synth never receives it, and the original note sounds until Stop.

**Fix:** Pass a note-off through when the effect has no record of its note-on, or let the track's sounding notes go when a sync adds or switches on a timed MIDI effect.

### - [x] 1503. Deleting a track that keys a sidechain leaves the listening device keyed for good by the deleted track's last 64 samples (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. Only tracks that are there count as a sidechain's key, so a deleted one's last block no longer holds anything down
- **To verify:** `playback_tests::a_deleted_key_track_lets_go`

`src/engine.rs:3393`: `sc_wanted` is built from the devices' `sidechain` ids, which `delete_track` doesn't clear, so `sync_with` keeps that `sc_bus` buffer and nothing writes to it again. Example: A Compressor on Bass is sidechained to Kick. Delete the Kick track while a kick is sounding. The Compressor gets the same loud 64-sample block as its key in every block, so Bass stays ducked until the sidechain is changed or the Set is reopened.

**Fix:** Keep and create `sc_bus` entries only for ids that are still tracks of the Set (or silence the others), so the device gets no key.

### - [x] 1504. Audio clips jump or crackle when the tempo changes while they play (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. An audio clip's place in its sound is kept from sample to sample and moves on at the tempo of the moment (`AudPos`); where it starts part-way in, the seconds are counted along the tempo lane. Repitch, the grain modes and unwarped clips alike
- **To verify:** `playback_tests::a_changing_tempo_leaves_no_jump_in_an_audio_clip`, `playback_tests::a_clip_cut_after_a_tempo_change_plays_on`

`src/engine.rs:7387`: `warped_sample` works out the elapsed seconds as all the clip's beats so far times 60 over the tempo of this moment, as if that tempo had held since the clip began. An unwarped clip's read position therefore jumps, and a warped clip's grain windows change phase at every step of a ramp. Example: An unwarped clip starts at beat 0 and the tempo lane steps from 120 to 121 BPM at beat 100. The read position goes from 50.0 s to 49.59 s, an audible skip back of 0.41 s. On a ramp the recording also changes pitch, though unwarped audio should ignore the tempo. Exports have the same fault.

**Fix:** Work out elapsed seconds over the tempo lane from the clip's start (`secs_between`), or keep a running position per playing clip.

### - [x] 1505. One track with a negative Track Delay puts every return and every grouped track out of time with the rest (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A negative Track Delay is a lead that Delay Compensation lines everything else up with, once for each meeting point (group, return, Audio To, Main), with Delay Compensation off too; the wait added at every stage is gone
- **To verify:** `engine::track_delay_tests::an_early_track_keeps_the_others_together`

`src/engine.rs:1121`: `delay_samples` adds the Set's wait to every track and return, and `track_delay` applies it at each stage. Sound passing through two of them (track then return, track then group, or Audio To) waits twice. Example: Set one track's Track Delay to -50 ms. An ungrouped track reaches Main 50 ms late as intended, but its reverb on a return comes 100 ms late, and a track inside a group also plays 100 ms late: 50 ms behind the ungrouped tracks.

**Fix:** Add the wait once per path: leave it out for returns and for tracks fed by others, whose input has already waited, and delay only a fed track's own sound by it.

### - [x] 1506. With a negative Track Delay in the Set, the metronome runs ahead of the music (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The wait for an early track is part of Delay Compensation's total, which the click already waits for (see #1505)
- **To verify:** `engine::track_delay_tests::the_click_waits_for_an_early_track`

`src/engine.rs:5159`: The other tracks wait for the early one (`delay_samples`), but the click waits only `pdc.total`, which doesn't include that wait. Example: One track is set to -100 ms Track Delay and the metronome is on. Every track at 0 ms plays 100 ms late, while the click plays on time, so all of them sound 100 ms behind the beat and a performer following the click records out of step with what they hear.

**Fix:** Add the Set's Track Delay wait to `click_lag`, and to the line's reserved room.

### - [x] 1507. An export or stem of a Set with a negative Track Delay starts with silence and loses the same length at its end (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. As #1506: exports and stems, in stereo and in 5.1, skip the same total
- **To verify:** `engine::track_delay_tests::an_export_starts_on_its_first_beat_with_an_early_track`

`src/engine.rs:8264`: `take_rendered` (and the 5.1 branch of `render_until`) skips only `pdc_total`, not the wait that `delay_samples` gives every other track. `render_track` avoids this by clearing the delays, `export_by` doesn't. Example: One track has -200 ms Track Delay. Export the loop range with a tail of 0: the file begins with 200 ms in which only the early track can sound, everything else sits 200 ms late, and the last 200 ms of the range is cut off, so the file no longer loops or lines up with the Set.

**Fix:** Skip the Set's Track Delay wait as well as `pdc_total`.

### - [x] 1508. A deactivated clip still moves the track's controls and bends its notes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The clip whose envelopes and notes' expression move the devices is never a deactivated one (`clip_env_at`), in a slot or in the Arrangement
- **To verify:** `playback_tests::a_deactivated_clips_envelopes_and_expression_do_nothing`

`src/engine.rs:2548`: `clip_env_at` returns the clip under the playhead without looking at `active`, so its volume, pan, send and device envelopes are applied, and its notes' expression goes to the instrument. `play_part` treats the same clip as silent. Example: Deactivate an Arrangement clip whose volume envelope fades to 0 and whose notes have pitch bends, then play the track live from a keyboard over that place. The live notes fade out and are bent by the clip that is switched off.

**Fix:** Leave out clips that aren't active in `clip_env_at`, for both the Session and the Arrangement branch.

### - [x] 1509. Switching Hi-Quality off cuts the ringing of an effect that doesn't report a tail (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The Hi-Quality wrapper says "not known" (0) when the effect in it does, so its ringing is kept as for one that isn't in Hi-Quality
- **To verify:** `engine::routing_engine_tests::switching_hi_quality_keeps_a_tail` (switched on and off, and what an Auto Filter says)

`src/oversample.rs:292`: The engine gives such an effect 4 seconds to ring out only when `tail_samples()` is 0 (engine.rs:6333), but the wrapper returns `CENTER` plus the inner tail, so 23 instead of 0. The old instance then gets 87 samples, already deep in its fade-out. Example: An Auto Filter (any type but Comb, which reports 0) at high resonance and a low cutoff runs in Hi-Quality. Switch Hi-Quality off while it rings. The old instance plays on for under 2 ms at about 4 % level, so the ringing stops with a click; switching Hi-Quality on lets it ring for up to 4 seconds.

**Fix:** Return 0 from the wrapper when the inner effect reports 0, or have the engine ask whether a tail is known. The existing test only switches Hi-Quality on.

### - [x] 1510. A note-off for a note the instrument never received can cut another held note of the same pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A note-off with an id ends only the note of that id, or one of its pitch that has none; one whose note never came here is left alone
- **To verify:** `note_tests::a_note_off_ends_only_its_own_note`

`src/engine.rs:671`: In `deliver_notes`, a note-off whose id isn't in `sounding` falls back to the oldest note of that pitch, removes its record, and so also skips the check that would hold the note-off back. Racks send every note-off to every chain and Velocity's Gate passes blocked notes' note-offs, so this does come up. Example: A rack has two velocity-zoned chains with samplers that know notes only by pitch. Hold C3 hard live (loud chain only) while a clip plays a soft C3 (soft chain only). When the clip's note ends, its note-off also reaches the loud chain, matches the live note by pitch, and silences it with the key still down.

**Fix:** When the note-off has an id, fall back only to records with id 0, and send nothing when no note matches.

### - [x] 1511. A clip or scene waiting to launch starts off the bar when the playhead is moved before it starts (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. Each launch and stop waiting remembers the quantization it goes by, and moving the playhead places it at the first step from there; a slot take waiting to begin too
- **To verify:** `playback_tests::moving_the_playhead_keeps_a_launch_on_the_bar`

`src/engine.rs:3789`: `launch` and `queue_row` store the start as a session-clock time worked out from the playhead's place then; `locate` moves the playhead but leaves `queued` as it was. Example: In 4/4 with 1 Bar quantization, launch a clip at beat 1: it is queued 3 beats ahead. Click the ruler at beat 10. The clip starts 3 beats later at beat 13, one beat into a bar, and stays off the bar lines and the metronome.

**Fix:** In `locate`, work the queued launches' and stops' times out again from the new position with their quantization (and `slot_rec_from` likewise).

### - [x] 1512. With the metronome off, a count-in clicks once too often, on the first beat of the recording (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. With the metronome off, no click falls on the count-in's end, the recording's first beat
- **To verify:** `playback_tests::the_count_in_stops_before_the_take`

`src/engine.rs:5133`: `counting` is decided by the block's start, but the click is looked for up to the block's end, so the block that crosses `count_in_end` also clicks on the end itself. Example: Metronome off, one bar of count-in, Record. The last count-in block starts a few samples before the marker and runs past it, so `b` equals `count_in_end` and is below `a_lim`. A fifth click plays on beat 1 of the take and can be picked up by an open microphone.

**Fix:** While only the count-in is clicking, skip a click at or after `count_in_end`.

### - [x] 1513. After Reset to Defaults (or its Undo) on a hosted plug-in, a control under automation can go back to the old patch's value (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A new patch gives a control that an envelope or modulator moves its resting value too
- **To verify:** `playback_tests::a_new_patch_is_where_a_control_goes_back_to`

`src/engine.rs:6320`: The `patch_no` branch loads the new state and refills `cache`, but leaves `rest`, where `drive` keeps the control's value from before the envelope took it. Example: A clip envelope moves a plug-in's cutoff. While it plays, Reset to Defaults loads the default patch. If the Set's own value for that control doesn't change, `drive` finds `r.1 == here` when the clip stops and sends the old patch's cutoff to the reset plug-in.

**Fix:** When a new patch is loaded, refresh `rest` for the driven controls from the plug-in's new values.
