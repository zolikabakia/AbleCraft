# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(135).md`](../ISSUES(135).md).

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

### - [x] 1324. Exporting stems while any return is soloed gives silent files (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. A stem's Set has the returns' Solo off, and Cue mode with it. Looked at every place a render makes a Set of its own (`render_track`, the bounce and freeze helpers in editops.rs, Export): only this one still had it
- **To verify:** `picks_tests::stems_are_heard_while_a_return_is_soloed`

`src/engine.rs:7941`: `stem_song` clears Solo on the tracks and mutes the returns, but leaves `r.solo` on, so `Song::solo_heard` still sees a soloed return and turns every track's own output off. `render_track` was fixed for the same thing (#1122), this sibling was not. Example: Solo return A and export with 'Main mix and each track'. In each stem Set `any_ret` is true and `any_track` is false, so `heard` is all false, and `mix_out` runs with `off` set. The returns are muted too, so every track file is silence and the export still reports success.

**Fix:** Set `r.solo = false` in the returns loop, as `render_track` does.

### - [x] 1325. Every render, and every newly loaded device, still starts devices on craft-libs effects at their default settings and glides to the Set's values (#968 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `sync_devices_from`, the one place the engine makes a device, gives it the Set's settings before `prepare`, so it starts there: renders, devices put in while it plays, racks and Hi-Quality alike (a hosted plug-in keeps its loaded patch). `CraftFx::reset` also puts its switched stages where their switches stand. An older test relied on the fault (a return's reverb let dry sound through at first), and the demo Set's recording was made again; no device's own golden sound changed
- **To verify:** `playback_tests::devices_start_at_the_sets_settings` (four devices, on the track, in a rack, with Hi-Quality, in a render and put in while it plays), `craftfx::tests::a_switched_stage_begins_afresh`

`src/engine.rs:5947`: `CraftFx::prepare` snaps to the parameters it has, but `sync_devices_from` calls `p.prepare(..)` straight after creating the device and only sends the Set's parameters afterwards (line 6039). The #968 test sets the gain before `prepare`, an order the engine never uses. Example: Export a Set with a Gain device at -96 dB and sound at beat 0. `prepare` snaps to 0 dB, then `set_param` only marks the device dirty, so the first block glides from full level to silence: about 20 ms of full-level sound. Trim with Phase Invert on crossfades from the un-inverted sound for 10 ms, and Pitch Shifter's Mix glides down from 100 %.

**Fix:** Send the parameters before `prepare`, or reset a newly made built-in effect once its parameters are in, and test it through `Rt::new_offline`.

### - [x] 1326. After the playhead is moved while playing, clips launched with 1 Beat, 1/2 or finer quantization start off the beat (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `next_step_at` works every launch step out from the arrangement position, the loop's end included; a clip in Repeat mode waits for the same steps. Every use of `quantized` (clip, scene, group row, stop, take) goes through it
- **To verify:** `playback_tests::short_launch_steps_are_the_arrangements_beats` (four steps; a clip, a scene, a stop, a repeating clip; after a move of the playhead and in a loop of 3.3 beats)

`src/engine.rs:3514`: `quantized` uses the arrangement position only for whole-bar steps and the session clock for smaller ones, but `locate` moves `beat` without moving `clock`. A loop whose length isn't a multiple of the step shifts them apart the same way. Example: While playing, click the ruler at beat 4 when the session clock is at 7.6, then launch a clip with 1 Beat quantization. It starts at clock 8.0, which is arrangement beat 4.4. It plays 0.4 beats off the metronome and the arrangement, and stays there.

**Fix:** Work the sub-bar step out from `self.beat` too: `self.clock + (next step at or after beat - beat)`, with the loop end handled as in `next_bars_at`.

### - [x] 1327. Giving a clip that has been playing for a while a follow action, or switching Follow Actions on, makes the track race through its clips, and a one-shot clip in the chain silences it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. An action whose time has gone by waits for the end of the round the clip is in
- **To verify:** `playback_tests::a_follow_action_given_late_waits_for_the_rounds_end` (given while it plays, Follow Actions switched on, after 1 and 2 rounds, a one-shot next)

`src/engine.rs:4412`: `follow_at` is worked out from the clip's original start with no lower limit, so it can lie far in the past. The next clip is then given that past time as its own start, so its action is overdue as well. Example: A 4-beat looping clip has played for 100 beats and Follow Action is set to Next. The action is queued at beat 4, and the next clip starts with `started_at` = 4, already due at 8. Each 64-sample block jumps to another clip, about 25 jumps in a row. If one of them doesn't loop, `play_part` finds `c0 >= end` and stops the track.

**Fix:** When `follow_at` is before this block, move it on by whole follow periods to the first one at or after `c0`.

### - [x] 1328. MPE Control does nothing for the instruments that take per-note expression, which are the ones it is meant for (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. MPE Control shapes each note's own bend, slide and pressure (`mpe_control`, by the same curves as the messages), on the track, in a rack of MIDI effects and in an instrument rack's chain, for its own chain only
- **To verify:** `playback_tests::mpe_control_shapes_each_notes_expression` (four places, drawn and played live)

`src/engine.rs:4733`: The note's bend, slide and pressure go to them through `tr.note_expr` and `note_expression_id`, while `mpe_control` only shapes the controller messages in `ctl`. An MPE port's per-note messages are even filtered out of `ctl` for these instruments. Example: Put MPE Control with Bend 0 % and Pressure 0 % in front of a Duo Synth or a granular instrument. Play it from an MPE keyboard, or play a clip with drawn note expression. Every note still bends and reacts to pressure in full.

**Fix:** Apply the Bend, Slide and Pressure amounts and curves to the `note_expr` entries as well, on the track and in rack chains.

### - [x] 1329. A device control moved by a session clip's envelope stays where the envelope left it after the clip stops, then jumps back at the next unrelated edit (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `drive` moves a block's controls and puts back those that were moved in the last block and aren't now, on tracks (racks and kit returns included), returns and Main; for the Arrangement's lanes at Stop too. A hosted plug-in goes back to the value it had itself, unless its knob was turned in the Set meanwhile. While an export rings out nothing moves
- **To verify:** `playback_tests::a_control_let_go_by_its_envelope_goes_back`, `playback_tests::a_plug_ins_control_goes_back_to_its_own_value`

`src/engine.rs:4738`: `apply_device_auto` writes the value into the plug-in and its cache, and nothing restores the Set's value when the clip or the envelope stops applying. Only the next sync does. Volume, pan and sends do go back at once, because `mix_out` reads the static value. Example: A clip's envelope closes a filter to 200 Hz at its end and the clip is stopped, or another clip without that envelope is launched. The filter stays at 200 Hz although its knob in the Set says 5 kHz. Moving any other knob later syncs the Set, and the filter jumps open.

**Fix:** Remember which controls an envelope drove last block, and set those no longer driven back to the track's own values.

### - [x] 1330. Playing a hardware synth through a track sends only the notes: the keyboard's pitch bend, mod wheel, sustain pedal and pressure never reach it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. Both ways out (MIDI To a port, External Instrument) get the keyboard's controllers and a clip note's expression, shaped by MPE Control, in their place among the notes and on the track's channel; expression only as it changes. The pedal comes up at Stop and on a synth the track no longer plays
- **To verify:** `playback_tests::a_hardware_synth_hears_the_keyboards_controllers`, `playback_tests::a_hardware_synth_hears_drawn_expression`; docs/TRY-OUTS.md has a row for a real synth

`src/engine.rs:4661`: `send_midi_out` is given `cc_msgs`, which holds only CC Control's messages. The `live_midi` messages and the clip's note expression are added later, to `ctl`, which goes only to the instruments inside AbleCraft. The External Instrument call at line 4668 has the same gap. Example: Set a MIDI track's MIDI To to a synth's port, or add an External Instrument, and play it from a keyboard. Holding the sustain pedal or moving the pitch wheel changes nothing on the synth.

**Fix:** Pass the track's live controller and expression messages to `send_midi_out` as well, in their place among the notes.

### - [x] 1331. With Chase MIDI Notes on, a long note that began before the arrangement loop is heard on the first pass only (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. A loop's wrap chases too, from the loop's start
- **To verify:** `playback_tests::a_note_from_before_the_loop_sounds_on_every_pass` (a note on the loop's first beat starts once a pass)

`src/engine.rs:4191`: The loop's wrap ends every held note (line 4169), but `chase_now` depends on `chase_pending`, which only a start or a locate sets. Example: A pad note runs from beat 0 to 16, the loop is 4 to 8, and playback starts at beat 4. The pad is chased in and sounds for the first pass. At the wrap it is cut off, and it stays silent on every later pass.

**Fix:** Also chase when `wrapped` is true, from the loop start.

### - [x] 1332. Starting or jumping into the middle of a note with a Chance below 100 % always plays it, even at 0 % (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. Both ways a note starts ask `note_now`, which rolls its Chance and Velocity Range
- **To verify:** `playback_tests::a_chased_note_keeps_its_chance_and_velocity`

`src/engine.rs:7022`: `chase_notes` never looks at `nt.prob`, while `emit_notes` rolls it. It also ignores the note's Velocity Range. Example: An arrangement clip has a 4-beat note at beat 0 with Chance 0 %. Playing from beat 0 leaves it silent, but playing from beat 1 with Chase MIDI Notes on makes it sound for three beats.

**Fix:** Apply the same `chance_roll(g, nt.pitch) >= nt.prob` test and `range_vel` in `chase_notes`; the roll depends only on position and pitch, so it gives the same answer.

### - [x] 1333. Hardware that follows AbleCraft's MIDI clock is never told to stop when the output comes back at another sample rate during playback (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `Rt::stop_clock` sends Stop to the clock ports before the engine is replaced
- **To verify:** `playback_tests::what_follows_the_clock_is_always_told`

`src/engine.rs:3790`: `rebuild_at` replaces the engine with a stopped one whose `clock_running` is false, so `send_clock` never sees running turn into stopped and sends no Stop. `release_midi_out` ends notes only. Example: A drum machine follows AbleCraft's clock while it plays through a 48 kHz interface. The interface is unplugged and the output reopens at 44.1 kHz. AbleCraft's transport is now stopped, but the drum machine only loses its clock and is still in play, waiting or free-running depending on the model.

**Fix:** When `clock_running` is true, send MIDI Stop to `clock_ports` before the engine is replaced.

### - [x] 1334. On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `stream_config` picks the setup: as many channels as the default has, else the default itself, converted
- **To verify:** `playback_tests::a_sound_card_is_opened_as_it_can_be`; docs/TRY-OUTS.md has a row for a real card on Linux

`src/engine.rs:7266`: `at_rate` takes the first supported format that matches, and cpal's ALSA list runs from the fewest channels up, so it picks a one-channel setup and `push` copies it to both sides. Its last resort (`at_rate(None)`) can likewise pick an 8-bit format that the `match` below refuses, though the default format with conversion would work. Example: The output card runs at 44.1 kHz only, and the input's default is stereo at 48 kHz but it also offers 1 to 2 channels at 44.1 kHz. The input opens with one channel, so a stereo recording has the same sound left and right.

**Fix:** Among the matching formats, ask for the default's channel count and a sample format the `match` handles, and otherwise keep the default.

### - [x] 1335. On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. 24-bit, 32-bit unsigned and 8-bit formats are played and recorded, input and output from one list (`FORMATS`, `with_format`); a default outside it gives way to the best format the card has
- **To verify:** `playback_tests::a_sound_card_is_opened_as_it_can_be` (each format there and back too); docs/TRY-OUTS.md has a row for a real card on Linux

`src/engine.rs:7590`: The input also refuses F64, which the output takes. Example: Pick an ALSA hardware output that offers S16 and S24_LE but not S32 or float. The default comes back as I24, `open` fails with 'unsupported sample format', and AbleCraft says to connect speakers and retries every 3 seconds, although 16-bit would have played.

**Fix:** Handle `cpal::I24` (and F64 on the input), or choose the best supported format among those handled.

### - [x] 1336. Unticking a port's Sync box, or switching the audio engine off, while playing leaves the hardware on that port without a MIDI Stop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. `Rt::set_clock_ports` tells a port that leaves to stop, and one that joins where the playhead is and to go on; `Rt::stop` sends the clock's Stop itself, so the engine switched off sends it. Found with it: a MIDI output coming or going moved the clock to another port's place in the list; the ports are found again by name
- **To verify:** `playback_tests::what_follows_the_clock_is_always_told` (engine off, a box unticked and ticked while playing, a port gone)

`src/engine.rs:3960`: `apply_clock_ports` just replaces `clock_ports`, and `send_clock` sends only to the ports in the new list, or clears `clock_running` when it is empty. Switching the engine off calls `rt.stop()` and closes the output at once, so usually no block runs to send the Stop. A port ticked during playback gets clock ticks but no Start for the same reason. Example: A drum machine follows AbleCraft's clock. Untick its Sync box during playback: the ticks end with no Stop, so it stays in play, waiting or free-running depending on the model. Tick it again: ticks arrive without Start or Continue, so a stopped drum machine stays silent until the transport is restarted.

**Fix:** Send Stop to ports leaving the list and Start or Continue to ports joining it, and send Stop directly when the engine is switched off.

### - [x] 1337. In a 5.1 Set, freezing, bouncing or consolidating a track with a Surround Panner bakes its place in the room into a stereo file (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. A track rendered on its own is rendered outside the room (`surround` off), and Freeze, Bounce Track in Place and Flatten leave its Surround Panner on the track, with the panner's automation and clip envelopes. Found on the way: an envelope with a step (two points on one beat) lost it in what a render keeps (`heard_envelopes`); each point keeps its own value now
- **To verify:** `picks_tests::a_frozen_track_keeps_its_place_in_the_room` (six channels before and after, with Keep on and off, with automation and with an envelope)

`src/engine.rs:7997`: `render_track` takes the mixer's part out of the render but leaves `s.surround` on, so the panner's gains and the stereo fold-down are rendered in. Example: Main Out is 5.1 and a track is panned to the back of the room, then frozen. The render is the fold-down of its rear channels, with left and right partly mixed and at a lower level. The frozen track, which has no devices, plays that from the front speakers.

**Fix:** Set `s.surround = false` in `render_track`, and check that the panner's place is kept for the rendered audio.

### - [x] 1338. A count-in from the Set's start clicks every beat with the weak sound, so its bar's first beat isn't marked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. `Song::bar_info` itself counts the bars before the Set's start back from it by its first signature, so the click marks them; the two places in the engine that did this on their own (the transport and the launch step) use it
- **To verify:** `bars_tests::a_count_in_counts_the_songs_bars` (from bar 1, and a count that begins before it)

`src/engine.rs:4974`: `song.bar_info(b + 1e-7)` holds places before beat 0 to bar 0, so `bar_start` is 0 and never equals a negative `b`. The transport and `next_bars_at` were corrected for negative beats (#1216, #1218), the click was not. Example: Record with a one-bar count-in from bar 1 in 4/4. The clicks at -4, -3, -2 and -1 all use the off-beat pitch, while the same count-in from bar 3 accents its first beat.

**Fix:** For `b < 0`, count the bar lines back from 0 by the first signature, as the transport does at line 4225.

### - [x] 1339. Switching Channel EQ's Low Cut on or off can click (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. Low Cut fades in and out over 10 ms, with the fade Trim's Phase Invert uses (`Fade`), and starts afresh each time
- **To verify:** `playback_tests::low_cut_switches_without_a_click` (by its knob and by an envelope), `craftfx::tests::a_switched_stage_begins_afresh`

`src/craftfx.rs:341`: The filter is simply skipped while the toggle is off, and it keeps the state it had when it was last used. Switched back on, it starts from that old state, with no crossfade in either direction. Example: Automate or click Low Cut on a bass track while it plays. The low end is removed or restored between two samples, and on switching on the filter also rings out the bass from the last time it ran, heard as a thump.

**Fix:** Crossfade the filtered and plain sound over a few milliseconds, as `run_then` does for Trim, and reset the filter once it is fully off.
