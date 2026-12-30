# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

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

### - [x] 1212. Notes sent to outside gear are cut after about a millisecond when they come from another track, or are held by Latch, Note Length or Echo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. Notes on outside gear are let go only when nothing owns them any more: another track's notes that are down (`TrackRt::routed`) and what the track's MIDI effects hold or wait to play (`holds_notes`) count now, playing or stopped; or when the track no longer sends there.
- **To verify:** `engine::note_tests::notes_to_outside_gear_last_as_long_as_they_should`

`src/engine.rs:4637`: The clean-up sends note-offs whenever this track has no events, held clip notes or live keys in a block, and it counts none of those other notes. With an External Instrument (`t.output` is empty) this happens even while playing; with MIDI To a port it happens while stopped. Example: Track B has an External Instrument and takes MIDI From track A, monitored In. A plays a 2-beat note: block k routes the note-on to B and pushes it to `ext_on`. In block k+1, B's `events`, `held` and `live_held` are empty and `t.output` is empty, so the note-off goes out and the hardware synth plays a 1 ms blip. Likewise, a key tapped through MIDI Latch into an External Instrument stops at key-up instead of latching.

**Fix:** Let go only of notes nothing still owns, for example when the track's MIDI effects hold or wait on nothing and no routed note is still down, or when the output or port really changed.

### - [x] 1213. Grouping a hosted plug-in into a rack while it runs puts its patch back to the one last stored in the Set, or to its defaults if none was stored (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:47 UTC. A running device that the new Set has in another place (a new rack, out of one, on another track) is taken there as it runs (`take_moved`), and no second instance is loaded for it (`prepare_devices` leaves it out of a new rack). It covers every device that makes or changes sound; MIDI effects and modulators start afresh, as before.
- **To verify:** `patch_tests::grouping_keeps_the_running_patch`

`src/engine.rs:5733`: `sync_devices_from` looks for a running device only in the list it stood in, so one that changes level is made anew from `d.state`, and the live patch goes with the old instance. Ungroup, a move to another track, and Undo of a delete hit the same lookup, and the Group action doesn't call `keep_hosted_states` first. Example: The person adds a VST3 synth, picks a patch in the plug-in's own window, then right-clicks the device and picks Group. The rack's id is new, so `prepare_devices` builds the rack and a new synth inside it from `d.state`, which is still None. The old instance is let go and the synth plays its default sound; Ctrl+Z makes another new instance and doesn't bring the patch back.

**Fix:** Look for running devices by id across the whole engine before making new ones, or take each running plug-in's state into the Set before an edit that moves or removes it.

### - [x] 1214. Pressing Back to Arrangement while playing silences held notes on every track, including tracks that were already playing the arrangement (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. Back to Arrangement (all tracks or one) touches only the tracks that were off the arrangement, and chases the notes under the playhead on those (`TrackRt::hand_back`).
- **To verify:** `engine::note_tests::back_to_arrangement_leaves_and_starts_the_long_notes`

`src/engine.rs:3592`: The global version calls `cut_notes` on all tracks, and neither it nor `back_to_arrangement_track` asks for a chase, so the long arrangement notes stay silent until their next note-on. Example: Track A plays a launched session clip while track B holds an 8-bar pad from the arrangement. The person presses Back to Arrangement at bar 3. B's pad stops at once and stays silent until bar 9, and any long note under the playhead on A isn't heard either.

**Fix:** Cut only tracks with `arr_off` set or a session clip playing, and chase the arrangement notes on the tracks handed back.

### - [x] 1215. Moving the playhead while a note sounds leaves silence if the new place is inside a long note of the same pitch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. A note ending because the playhead moved no longer keeps the chase from starting the long note at the new place. #283's test moved from silence, so it never met one. Also: moving the playhead no longer cuts the notes of a session clip, which plays on.
- **To verify:** `engine::note_tests::moving_inside_a_long_note_keeps_it_sounding`

`src/engine.rs:6791`: `locate` only sets the held notes' remaining length to 0. `chase_notes` runs before those entries are removed, finds the pitch still in `held`, and skips the note; the old note's note-off then goes out in the same block. The #283 test starts from a place where nothing sounds, so it misses this. Example: A 16-beat C3 pad plays in the arrangement with the playhead at beat 4. The person clicks the ruler at beat 10, inside the same note. Chase sees C3 in `held` and skips it, then the old C3 gets its note-off, so the pad is silent from beat 10 to 16.

**Fix:** Have `chase_notes` ignore held entries that have no time left, or send the note-offs before chasing.

### - [x] 1216. A clip or scene launched during a count-in from the Set's start begins at once instead of on the bar (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. Before the Set's start the bar lines are counted back from it, so a clip or scene launched in a count-in (or while waiting for other copies) waits for the next one.
- **To verify:** `engine::playback_tests::a_launch_in_the_count_in_waits_for_the_bar`

`src/engine.rs:2785`: `next_bars_at` clamps the playhead to 0 with `beat.max(0.0)` and then returns `clock + (start - pos)`, which for a negative beat is simply the clock now. The wait for other copies under Network Sync has the same negative beat. Example: Count-in of 1 bar from beat 0, launch quantization 1 Bar. At beat -2.5 the person launches a clip: pos = 0, start = 0, so it returns the current clock and the clip starts 2.5 beats early, off the bar grid for good.

**Fix:** Measure the distance from the real beat (`clock + (start - beat)`), with bar lines counted back from 0 for negative beats.

### - [x] 1217. With Network Sync on and other copies playing, starting the transport by launching a clip or scene plays it out of step with them (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. What starts the transport (a clip, a scene, a group's row, a clip kept ready from the last stop, a slot take) begins where the song does, after Network Sync's wait, not at its start.
- **To verify:** `engine::playback_tests::a_launch_that_starts_the_transport_keeps_step_with_other_copies`

`src/engine.rs:3633`: `play` moves beat and clock back by the wait so that beat 0 lands on the others' bar line. `launch`, `launch_scene`, `launch_row` and the resumed clips then start at `self.clock`, which is the beginning of that wait. Example: Another copy is at beat 1.5 of its 4-beat bar. Here the transport is stopped at 0 and a clip is clicked. `play` sets the clock to -2.5 and the launch uses at = -2.5, so the clip's beat 1 sounds immediately at the others' beat 1.5 and stays 2.5 beats off their bars.

**Fix:** When `play` has moved the clock back, start those clips at the clock position before the wait was taken off.

### - [x] 1218. After a count-in from the Set's start, plug-ins and devices are told a sample and seconds position that is ahead by the whole count-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. Before the Set's start plug-ins are told a time before 0, which reaches 0 at its first beat, in a count-in and in Network Sync's wait.
- **To verify:** `engine::playback_tests::plug_ins_are_told_the_time_before_the_start`

`src/engine.rs:4162`: At a negative beat the place is worked out with `a0.max(0.0)`, giving 0. It is then counted up block by block through the count-in and is not worked out again at beat 0, because the beat didn't jump. The Network Sync wait does the same. Example: 120 BPM at 48 kHz with a 1-bar count-in from beat 0. `trans_samples` is 0 at beat -4 and reaches 96,000 at beat 0. Hosted plug-ins that sync to the sample or seconds position run 2 s ahead of the song until the next locate or loop wrap.

**Fix:** Start from a negative time (the count-in's length before 0), or work the place out afresh when the beat crosses 0.

### - [x] 1219. A note passed from another track hangs if the receiving track stops hearing its input while the note is down (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. Each track remembers which notes another track passed on and holds down, and ends them when it stops hearing that track (Monitor, arm, MIDI From, MIDI To, the track deleted) or when that track's notes are cut off.
- **To verify:** `engine::note_tests::a_note_from_another_track_never_hangs`

`src/engine.rs:4492`: When `hears` turns false (Monitor set to Off, or the track disarmed in Auto) the routed events are thrown away, note-offs included. The live-keys path handles this case for `keys_in`, but the routed path does not. Changing the MIDI From or MIDI To routing mid-note loses the note-off in the same way. Example: Track B (a synth, MIDI From A, Monitor Auto, armed) is sounding a held note played by A. The person disarms B. A's note-off is cleared from `midi_route[B]`, so B's synth drones until Stop.

**Fix:** Remember the routed notes that are down and end them when the track stops hearing the source or the route changes, or at least let note-offs through.

### - [x] 1220. Audio drops out for up to 63 samples whenever a session clip is replaced or stopped in the middle of a block, which is heard as a click (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. What a track plays goes on, sound and notes, up to the exact frame of a queued launch or stop (`play_part`, run for both parts of the block); a Legato clip starts at that frame too, not with the block.
- **To verify:** `engine::playback_tests::a_change_in_the_middle_of_a_block_leaves_no_gap`, `engine::playback_tests::the_last_notes_before_a_change_are_played`

`src/engine.rs:4397`: The pending launch or stop swaps `tr.playing` before the block is mixed. Only the new clip is then mixed, from its own start, and the part of the block before `at` plays neither the old clip nor the arrangement. Example: A looping pad sample has a follow action Play Again or Next, or another audio clip is launched on the bar. The bar line falls 50 samples into a 64-sample block, so those 50 samples are silent between two full-level clips and every such change clicks. A quantized Stop cuts the audio up to 63 samples early the same way.

**Fix:** Mix the outgoing clip (or the arrangement) for the block up to `at`, then the new one from there.

### - [x] 1221. A drum kit inside an instrument rack plays its pads without their own effects, sends and return chains (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. One function plays an instrument on a track and in a rack's chain (`play_instrument`), so a kit's pad effects, sends and returns sound in a rack too.
- **To verify:** `engine::note_tests::a_kit_in_a_rack_keeps_its_pads_effects`

`src/engine.rs:6725`: `process_rack` calls `dv.plugin.process` for every instrument, while only the track-level path uses `kit_with_pad_fx`. The kit's effect latency is still counted by `dev_latency`, so Delay Compensation makes other sounds wait for effects that never run. Both the chain's Add Device menu and Group allow a kit in a rack. Example: A Drum Sampler Kit has a reverb on the snare pad and Send A to a kit return. The person right-clicks it and picks Group. The snare turns dry and the return goes silent, though the panel still shows both.

**Fix:** Call `kit_with_pad_fx` here for a `drum_kit` with a non-empty `kit_sep`, as `run_devices_in_order` does.

### - [x] 1222. Hardware following AbleCraft's MIDI clock runs one clock tick late, about 21 ms at 120 BPM. After Start or Continue, the first timing clock marks the position itself, but `clock_acc` starts at `passed` (0 on a sixteenth), so the first tick goes out 1/24 beat after the downbeat (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. The clock tick that marks the position itself goes out right after Start or Continue, so hardware plays its first step on the beat. (With real gear: docs/TRY-OUTS.md.)
- **To verify:** `engine::playback_tests::the_first_clock_comes_with_start`, `engine::cycle14_tests::hardware_clock_stands_where_the_playhead_does`

`src/engine.rs:3935`: Line 3940 does the same after a loop wrap or a locate. Example: Playback starts at beat 0 at 120 BPM with a drum machine on a Sync port. It receives Start, then its first clock 20.8 ms later, and plays its first step then. Its pattern trails AbleCraft's by 20.8 ms throughout.

**Fix:** Send one clock immediately with Start or Continue (begin the count one tick higher), and check it against a real slave.

### - [x] 1223. The metronome misses or fails to accent the loop's first beat when the loop's length isn't a whole number of clicks or bars (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. After a wrap the click is looked for from the loop's start itself, as the notes are, and none sounds on the loop's end.
- **To verify:** `engine::playback_tests::the_click_marks_the_loops_first_beat`

`src/engine.rs:4924`: After a wrap the playhead stands a hair past the loop start. Notes make up for that with `e0`, but the click uses `a0`, so `ceil` moves on to the next beat, and the 1 Bar rhythm (line 4921) moves on to the next bar. Example: Loop from 0 to 3.5 in 4/4 with the metronome on. After each wrap a0 is about 0.00001, so the next click is at beat 1 and the loop's first beat has no click. With a loop from 0 to 3, the only click there is the one at beat 3, which sounds as a weak beat instead of the bar's accent.

**Fix:** Use `e0`, the loop start, for the click's search after a wrap, and don't click on the loop's end itself.

### - [x] 1224. A sidechained effect in a drum kit's return chain ducks too early when a pad has an effect with latency (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:26 UTC. A kit's return chains start, for their keys, once the kit's slowest pad is done; the pads' own chains start with the kit.
- **To verify:** `engine::playback_tests::a_kit_returns_key_waits_for_the_slowest_pad`

`src/engine.rs:3294`: `key_lags` starts the return chains at the same time `at` as the kit itself, but `kit_with_pad_fx` feeds the returns with pads already held back by the slowest pad's latency (`slow_pads`). Example: One kit pad has an effect with 2,048 samples of latency, and a kit return has a compressor keyed by the kick track. The return's sound arrives 2,048 samples (43 ms) after the time the key is lined up for, so the compressor ducks 43 ms before the sound it should duck.

**Fix:** Start the return chains at `at` plus the pads' latency from `kit_latency`; the pads' own chains stay at `at`.

### - [x] 1225. A delay or reverb in a rack chain that was muted or soloed out plays its old tail when the chain comes back (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. A device that stops running - switched off, or in a chain muted or left out by Solo, at any depth - is reset then (`silence_stopped`). A Looper's loop and a frozen sound stay; a hosted plug-in is left as it is.
- **To verify:** `engine::note_tests::a_delay_that_stopped_comes_back_silent`

`src/engine.rs:6636`: A silent chain only gets its note-offs through `chain_note_offs`; its effects are neither run nor reset, so their buffers freeze. A track's own effect switched off and on again (line 6222) freezes the same way, although `sync_devices_from` already avoids this for a retiring instance. Example: An effect rack chain has an Echo with repeats sounding. The person mutes the chain, and two minutes later unmutes it while nothing is playing: the two-minute-old echoes burst out.

**Fix:** Keep running a silent chain's effects on silence, or reset them when the chain or device comes back on.

### - [x] 1226. A CC Control in a muted or soloed-out chain of a MIDI effect rack still sends its controllers to the instrument (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. A CC Control in a silent chain sends nothing and says everything again when the chain comes back; an MPE Control in a chain left out by another's Solo no longer shapes the messages.
- **To verify:** `engine::note_tests::a_silent_midi_chain_sends_no_controllers`

`src/engine.rs:6566`: `apply_midi_rack` works out `silent` but calls `cc_control_msgs` regardless. `mpe_control` (line 5383) checks Mute but not Solo, so a chain left out by another's solo still shapes the messages. Example: A MIDI rack has chain A (plain) and chain B with a CC Control set to Mod Wheel 127. The person mutes chain B and moves its Mod Wheel knob: the instrument's vibrato still follows it.

**Fix:** Skip CC Control when `silent`, forgetting what it sent so that it sends again when the chain returns, and apply the solo rule in `mpe_control` too.

### - [x] 1227. Freezing or bouncing a session MIDI clip ignores its launch Velocity setting, so it comes out louder or softer than it played (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:30 UTC. `launched_vel` scales a note by its clip's launch Velocity in both places: the session branch of `render_chunk` and the clip `render_session_clip` puts in the arrangement (its Velocity Range with it).
- **To verify:** `app_tests::a_frozen_clip_keeps_its_launch_velocity` freezes tracks through `freeze_track` and compares the rendered audio.

`src/engine.rs:7812`: `render_session_clip` puts the clip into the arrangement, but only the session branch of `render_chunk` (line 4422) scales note velocities by `launch_velocity`. Example: A session clip's notes have velocity 120 and its launch Velocity is -60%, so it plays at velocity 48. The person freezes the track: the clip is rendered at velocity 120 and plays back much louder and brighter than before.

**Fix:** Scale the notes' velocities by `launch_velocity` in the clip that is rendered, the same way line 4424 does.
