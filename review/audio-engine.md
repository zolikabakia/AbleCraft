# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(206).md`](../ISSUES(206).md).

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

### - [x] 1506. With a negative Track Delay in the Set, the metronome runs ahead of the music (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), partial:** The click now waits with the music: the named test fails with the wait taken off the click and with no wait at all. But the finding's last point, recordings out of step, is not solved: `place_audio_takes` and `place_slot_take` (src/app.rs:7963, 7882) do not take the wait off a take. With one track at -100 ms, a take played exactly to the click plays back 100 ms after the other tracks; before the fix it landed with them. Fix: count the Delay Compensation total that was in force while recording (`pdc_total`) as part of the take's latency, in both places, and add a test.
- **Validation 2026-12-31 (separate reviewer), broken:** The click and takes begun with the transport, in a count-in, a punch, a loop or a slot are right (672 cases tried; the tests fail with the wait not taken off, or the click not waiting). But the fix brings in a loss: an audio take begun by pressing Record while the song already plays loses the first stretch that was played, as long as the wait. With a track at -100 ms, Record pressed as beat 1.9 is heard: the take starts at beat 2.10 and the hit played on beat 2 is not in it nor in its file, while the MIDI note of the same moment is recorded; before the fix the hit was kept, only late. Cause: `Take::heard_after` (src/engine.rs:1571) always leaves out the first `pdc.total` frames of the input and the take's start stays the transport's place (src/engine.rs:4946). Fix: when the transport has already played on for at least the wait without a jump, begin the take at the place heard (`Rt::heard().beat`) and leave nothing out (lag set, skip 0); leave out only what lies before the transport's own start, the count-in's end or the slot's launch step. Add this case to `takes_land_where_they_were_played`
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The wait for an early track is part of Delay Compensation's total, which the click already waits for (see #1505)
- **Fixed again:** 2026-12-31 12:20 UTC. A take leaves out as much of its beginning as Delay Compensation makes everything wait while it records (`Take::heard_after`), so it lies where it was played; a wait that changes in the middle moves only what comes after. Notes, the pads and keys held at the start, and Capture MIDI go by the place that is heard (`Rt::heard`). With no wait everything lands as before
- **Fixed again:** 2026-12-31 23:38 UTC. An audio take begun by Record while the song plays now begins at the place that is heard and leaves nothing out: `played_on` (src/engine.rs) works out from `Rt::passed` how long the transport has played on without a jump, and the take skips only the part of the wait that lies before that (the transport's own start, a count-in's end, a move of the playhead, a tempo change). Takes begun with the transport, after a count-in, in a punch, a loop and a slot, and Sets without a wait, land as before. Looked at the other places that take a wait off (`place_audio_takes`, `place_slot_take`, Capture MIDI, held notes): they already go by the place heard
- **To verify:** `engine::track_delay_tests::the_click_waits_for_an_early_track`; for the rest: `app::recording_tests::takes_land_where_they_were_played` (audio and MIDI, Arrangement and slot, looped too; no delay, a negative and a positive one, a latent device, and both), `app::recording_tests::a_wait_that_changes_leaves_the_take_in_step`, `engine::playback_tests::the_place_heard_is_the_wait_behind`, `engine::playback_tests::knowing_what_is_heard_asks_for_no_memory`; for the last fix: `app::recording_tests::a_take_begun_while_playing_keeps_what_was_played` (Record pressed while it plays, right after Play, after a move, over a tempo change; no wait, a track at -100 ms, a latent device), `app::recording_tests::takes_land_where_they_were_played`

`src/engine.rs:5159`: The other tracks wait for the early one (`delay_samples`), but the click waits only `pdc.total`, which doesn't include that wait. Example: One track is set to -100 ms Track Delay and the metronome is on. Every track at 0 ms plays 100 ms late, while the click plays on time, so all of them sound 100 ms behind the beat and a performer following the click records out of step with what they hear.

Also found by the review of part 1 (`src/engine.rs:4947`): Pressing Record while the song already plays loses the start of an audio take, for as long as Delay Compensation's wait (known as #1506, fixed in part; still present). `Take::heard_after` always leaves out the first `pdc.total` frames, and the take's start stays at the transport's place `a0`. Fix: when the transport has already played on for at least the wait without a jump, start the take at `Rt::heard().beat` and leave nothing out. Leave out only what lies before the transport's start, the count-in's end or the slot's launch step. Example: A track is at -100 ms and the tempo is 120 BPM. Record is pressed as beat 1.9 is heard and a hit is played on the heard beat 2. The first 100 ms of input are thrown away and the take begins at beat 2.1, so the hit is not in the take or its file.

**Fix:** Add the Set's Track Delay wait to `click_lag`, and to the line's reserved room.

### - [x] 1580. A note can hang until Stop when two notes of the same pitch in a clip begin on the same frame (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. A held note whose end would fall on or before its own note-on is taken out instead (`end_held`, src/engine.rs). Used in all three places that shorten held notes: a new note of the same pitch (`emit_notes`), a launch and a stop; `chase_notes` too
- **To verify:** `engine::held_tests::two_notes_on_one_frame_both_end` (doubled, pulled together by a groove, chased; Arrangement and slot), `engine::held_tests::a_launch_lets_go_of_a_note_begun_on_its_frame`

`src/engine.rs:5883`: `emit_notes` ends the earlier copy at the new note's own offset. Events are sorted with note-offs first, so that note-off comes before the note-on it belongs to; `deliver_notes` drops it as unknown and the first note never ends. A note chased in at the block's start (`chase_notes`) has the same problem when another note of its pitch begins there. Example: A MIDI clip has two C3 notes at beats 1.0 and 1.06 and a Groove Pool groove with Quantize at 100 %, so both play at 1.0 (a MIDI file with doubled notes does the same). The block's events become off(A), on(A), on(B). off(A) finds no record and is skipped. Later only B gets a note-off, so A sounds on an instrument that tells notes apart by id until Stop is pressed.

**Fix:** Never move a held note's end to or before its own note-on. Either skip or replace the earlier note when both start on one frame, or put its end at least one frame after its start, and do the same where a launch shortens held notes with `h.1.min(off)` (around line 4829).

### - [x] 1581. Drawing a Transposition envelope on an unwarped audio clip makes the audio race, run backwards or jump instead of gliding in pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. `AudPos` keeps how much of the sound has gone by (`tape`) and adds to it at the pitch of each moment (`turn`, `wound`); begun in the middle, the Transposition envelope is added up to there (`wind_to`). Turning the clip's Transpose while it plays goes on from where it is, too. A steady pitch, and every warped clip, reads as before. Looked at the other readers of `clip_pitch`: the warped modes use it within a grain only
- **To verify:** `engine::held_tests::a_gliding_pitch_reads_on_from_where_it_is` (up and down, 1 and 12 semitones, the envelope and the knob, from the start and from the middle, Arrangement and slot)

`src/engine.rs:7817`: `warped_sample` reads at `out_secs * pitch`, that is, all the time played so far multiplied by the pitch of this moment. Each change of pitch therefore moves the read place by an amount that grows with the time already played. Turning the clip's Transpose while it plays jumps the same way. Example: An unwarped clip has played for 10 s when its envelope rises by 1 semitone over half a second. The read place moves from 10.0 s to about 11.1 s of audio in 0.5 s, so it plays at more than twice the speed during the ramp. A fall of 1 semitone over the same time reads almost standing still or backwards.

**Fix:** Keep the read place in `AudPos` as a sum of `sample_secs * pitch` per sample, and work it out by integrating the envelope when playing begins somewhere new.

### - [x] 1582. MIDI Humanize can silence a looping sustained note shortly after it restarts (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. A note-on that finds its own earlier note-off still waiting sends that one first (`again_after_its_off`); notes put off in time all go through `put_note`: Humanize, Strum, Echo and Note Duration (both triggers). Note Repeat, Bounce and the Arpeggiator give each note they make an id of its own and weren't affected
- **To verify:** `engine::held_tests::a_looped_note_sounds_on_behind_effects_that_move_it` (5 effects, 12 passes, Arrangement and slot)

`src/engine.rs:2424`: Each note-on gets its own random delay, and the note-off keeps the delay of the note it ends. When a note runs up to its own next start, the new note-on can come out before the old note-off. A clip note has the same id on every pass, so that late note-off ends the new note. MIDI Strum with alternating direction (its place in the chord changes, line 2353) and MIDI Length set longer than the loop have the same fault. Example: A 1-bar looping clip holds one note for the whole bar, with Humanize Timing at 50 ms. The first pass is delayed by 40 ms and the second by 5 ms. At the loop's start the new note-on plays at +5 ms, and at +40 ms the first pass's note-off arrives with the same id and ends it. The rest of the bar is silent.

**Fix:** When a note-on comes for a pitch and id whose note-off is still waiting in `pending`, send that note-off first, or give each played copy an id of its own.

### - [x] 1583. Volume, pan and send automation is heard early whenever Delay Compensation makes the tracks wait (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2026-12-31 23:38 UTC. Volume, pan and sends (lanes and clip envelopes), the returns' and Main's, and the lanes of effects on groups, returns and Main are read at the place of the sound they are applied to: `Back` (src/engine.rs) looks it up in `Rt::passed` by the wait of each stage (`Pdc::fader`, `Pdc::ret_fader`, `Pdc::ready`), and `Played` remembers which clip played there. Without a wait nothing changes. Not moved with it, as before: modulators aimed at the mixer and tempo-synced effects' own clocks on groups, returns and Main (they go by the transport), and the lanes of an effect that follows a latent one in the same chain
- **To verify:** `engine::wait_tests::the_mixer_moves_with_the_sound_it_holds` (11 lanes, 4 reasons to wait - a slow effect inside a group too -, looped or not, past a move, two launches and Back to Arrangement), `engine::wait_tests::an_export_moves_its_mixer_with_the_sound`, `engine::track_delay_tests::delay_compensation_lines_up_groups_sends_and_returns`

`src/engine.rs:5594`: `mix_out` gets a buffer that was already held back by the devices' latency and `pdc.wait`, but reads the lanes at `a0`, the transport's place now. Clip volume and pan envelopes, the returns' lanes and Main's own volume and pan (around line 5300) are read the same way. Example: One track is set to a Track Delay of -100 ms, so every other track waits 100 ms. A volume lane that cuts a track to silence exactly on beat 5 takes effect on sound from 100 ms before beat 5, so the last hit before the cut is chopped. An export leaves out the wait at its start but keeps the shift, so the file has the same fault.

**Fix:** Read the mixer's lanes at the beat the buffer holds, by keeping back the beat by each stage's total wait (`Rt::passed` already remembers the places).

### - [x] 1585. Clicking the launch button of a deactivated Gate or Repeat clip stops the clip that is playing on that track (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. `launch_held` says whether anything was launched and changes nothing for a deactivated clip; the button remembers the hold (`clip_hold`) only then
- **To verify:** `app::cut_tests::a_deactivated_gate_clips_button_stops_nothing` (the button itself, Gate and Repeat, active and not)

`src/engine.rs:3827`: `launch` refuses a deactivated clip, but `launch_held` carries on: it sets `repeat_held`, and `App::launch_clip_held` remembers the hold. Letting the button go then calls `stop_held`, which stops the track. Example: A track plays the clip in slot 1. The clip in slot 2 is in Gate mode and deactivated. Pressing its launch button starts nothing, as intended, but releasing the mouse queues a Stop and slot 1's clip stops at the next bar.

**Fix:** Have `launch_held` return whether anything was launched, change nothing for a deactivated clip, and set `clip_hold` only when it did launch.

### - [x] 1586. "Main mix and each track" writes a silent file, with no warning, for a track set to Ext (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. `stem_song` keeps the tracks whose Audio To leads into the track, as it does a group's members (muted ones stay muted), and sends the track - and the tracks its sound goes through - to Main when they are set to Ext. Out or Sends Only
- **To verify:** `app::cut_tests::each_tracks_file_has_its_sound_wherever_it_goes` (a bus, a muted feeder, Ext. Out, Sends Only, a track through a bus to Ext. Out), `engine::routing_engine_tests::a_stem_follows_audio_to_another_track`

`src/engine.rs:8746`: Out or Sends Only, and for a bus that other tracks feed by Audio To. `stem_song` keeps the track's own output, so an Ext. Out track plays into the sound card pairs that an export doesn't write, and a Sends Only track reaches only the muted returns. For a bus it mutes the tracks that feed it, though it keeps the members of a group. Example: Two drum tracks have Audio To set to an audio track "Drum Bus", and a bass track is set to Ext. Out. Exporting the main mix and each track says all files were exported, but the files for Drum Bus and the bass hold only silence. The same drums put in a group give a group file with their sound.

**Fix:** Send the stem's own track to Main when its output is Ext. Out or Sends Only (`render_track` already clears the output), and keep the tracks whose Audio To leads into it, as for a group's members.

### - [x] 1679. The Tempo Follower hears a damaged input when the sound card's buffer isn't a multiple of 64 frames (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. The engine remembers how many frames the last block put into `in_buf` (`Rt::in_n`) and gives the follower exactly those
- **To verify:** `engine::held_tests::the_tempo_follower_hears_all_of_the_input` (buffers of 64, 100, 441, 480 and 1,024 frames)

`src/engine.rs:4454`: `render_chunk` feeds it `n` samples of `in_buf`, but `in_buf` still holds the block before, whose length was different. After a short block it gets that block plus zeros, and after a long one the end is dropped. Example: With a 480-frame buffer (10 ms at 48 kHz) the blocks are seven of 64 and one of 32. The 32-frame block feeds only half of the 64 samples waiting, and the next one feeds 32 real samples and 32 zeros. Every 10 ms a piece of the input is lost and replaced by silence, which disturbs the levels the onset detection works from.

**Fix:** Remember how many frames the last block put into `in_buf` and feed exactly those, or feed the follower after this block's input is read.

### - [x] 1680. CC Control inside an instrument rack's chain sends its messages in the reverse order from one on the track (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. Both places in a rack's chain count the messages put in front (`in_front`), so they stay in order
- **To verify:** `engine::held_tests::cc_control_in_a_chain_keeps_its_order` (a chain, and a MIDI effect rack in a chain)

`src/engine.rs:7596`: Each message is put in with `cctl.insert(0, ..)`, so the last one made comes first; line 7590 does the same for a MIDI effect rack in a chain. On a track they are appended in order. Example: CC A and CC B of a CC Control are both set to controller 74, with values 20 and 100. On a track the instrument ends at 100, because B comes last. Grouped into an instrument rack the same devices end at 20. Pairs that depend on order, such as an RPN's 101 then 100, also arrive the wrong way round.

**Fix:** Count the messages inserted and put each at that index, so they stay in order in front of the block's other messages.

### - [x] 1681. A burst of controller messages can make the audio thread ask the system for memory, which can cause a dropout (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 00:24 UTC. A track's controller list has room for 512 messages, and a block takes at most 384 live ones; the rest wait for the next block, the notes after them too, so the order stays
- **To verify:** `engine::held_tests::a_flood_of_controllers_asks_for_no_memory`

`src/engine.rs:1387`: `TrackRt::new` gives a track's controller list (`ctl`) room for 64 messages, but `render_chunk` fills it with every message that `App::live_midi` queued since the last screen frame, plus CC Control's and the note expression's. `App::live_midi` puts no limit on how many it queues. Example: The window draws slowly for a moment while a controller's knobs and pitch wheel are moved, so more than 64 messages for one armed track are handed over in one screen frame. They all land in the next 64-frame block, the list grows past its room, and the audio callback allocates memory while it should be playing.

**Fix:** Give the list the 512 places that a rack chain's list has (line 6550), and pass on no more than fit in one block.

### - [ ] 1736. A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened (Medium)

- **Status:** Open
- **Found:** 2027-01-01 02:21 UTC, commit `24f7a6c8f` (The person's question about plug-ins and Delay Compensation)

`vendor/soundcraft-clap-host/src/plugin.rs:265`: The host reads the plug-in's latency only in `prepare`, when it activates it. (1) `src/engine.rs:6880` calls `prepare` before `load_state` (6886), so a saved patch that changes the latency is counted with the latency of the plug-in's defaults; a patch given later (`patch_no`, Undo, Reset to Defaults) likewise. (2) When a plug-in changes its latency while loaded, it asks for a restart (`request_restart`) and reports `latency.changed` while it is activated again. `src/ffi/host.rs:79` and `:126` only set `restart` and `latency_changed`, and nothing ever reads either, so the restart never happens. A change of its ports asked for the same way is missed too. VST3 is right for latency (`latency_changed` is read in `process`), but `restart_requested`, set for every other kind of restart, is never read there either. Found by reading, not tried with a real plug-in. Example: A CLAP look-ahead limiter on the drum track reports 0 samples by default and 480 with look-ahead on. Switch look-ahead on: the plug-in asks for a restart, AbleCraft ignores it, and depending on the plug-in either its look-ahead doesn't start or the drums play 10 ms behind the other tracks. Save and reopen the Set: the delay is read before the saved state is loaded, so it still counts as 0, and an export has the same fault.

**Fix:** Give a hosted plug-in its saved state before it is activated, or activate it again after `load_state`; and act on a pending restart off the audio thread: stop processing, deactivate, activate, read the latency and ports, and hand it back at a sync, with the delay lines' room reserved as for any latency that rises (#586, #592). Keep its sounding notes and its state. Check whether VST3's other restart flags (I/O, reload, parameter titles) need the same. Test it with the stand-in plug-in: a latency that comes with its state, and one that changes with a control and asks for a restart.
