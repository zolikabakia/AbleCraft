# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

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

### - [x] 1046. Freeze loses a hosted plug-in's unsaved patch, and renders don't use it (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `keep_hosted_states` takes every running plug-in's patch into the Set, and into the Set Undo goes back to, before each export, stem export, freeze and bounce.
- **To verify:** `app::app_tests::freeze_keeps_the_plug_ins_patch_as_it_is` (with a stand-in patch); a try-out with a real VST3

`src/app.rs:5397`: `freeze_track` and `export_now` take the Set as it is, but a plug-in's current state only reaches the Set through `take_hosted_states`, which runs on saving. The offline engine then loads the state from the last save. Example: Load a VST3 synth, pick a patch in its own window and press Freeze without saving first. The render plays the plug-in's default patch. The running plug-in is dropped with the track's devices, so Unfreeze brings back the default patch and the chosen one is gone. Export Audio also plays the old patch.

**Fix:** Call `take_hosted_states` before every export, freeze and bounce, and before the original is kept in `frozen`.

### - [x] 1047. An exported fade-out jumps back to full level for the tail (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. While an offline render rings out, the mixer goes on reading its lanes where the song ended (`Rt::ring_beat`): tracks, returns and Main. `tests/golden/demo-set.json` recorded again: only the demo's two-second tail changed.
- **To verify:** `engine::render_track_tests::an_export_follows_the_mixer_to_its_end`

`src/engine.rs:4775`: `render_until` sets `playing = false` at the end of the range. The main bus (here) and `mix_out` (:5028, volume, pan and sends) then drop the automation and use the static fader values. Example: Main's volume lane fades to silence over the last 8 bars, the fader sits at 0 dB, and a track has a long reverb. The song fades out, then the 2 s tail plays the reverb at 0 dB: a clear burst after the fade in the exported file.

**Fix:** While an offline render rings out its tail, keep reading the mixer lanes at the end beat.

### - [x] 1048. Freezing, bouncing or consolidating a track assigned to crossfader A or B makes it 3 dB quieter (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `render_track` leaves out the crossfader assignment and Split Stereo Pan, which playback applies.
- **To verify:** `engine::render_track_tests::a_track_render_leaves_the_mixer_out`

`src/engine.rs:7510`: `render_track` resets volume, pan, sends and group but not `xfade`, and an offline `Rt` starts with `xfader: 0.5`, so `mix_out` multiplies by cos(45°). The frozen track keeps its assignment, so the crossfader is applied again on playback. Example: Assign a track to A with the crossfader fully at A and press Freeze. The render is at 0.707 gain, so the frozen track plays 3 dB lower than before.

Also found by the review of part 5 (`src/editops.rs:953`): Consolidated audio gets the track's crossfader assignment and Split Stereo Pan twice. `render_audio_range` / `render_track` reset volume, pan, sends and output, but leave `xfade`, `split_pan`, `pan_l` and `pan_r` on the rendered track. The offline engine's crossfader sits at 0.5. Fix: set `xfade = 0` and `split_pan = false` on the rendered track, best in `render_track` so Freeze is covered too. Example: A track is assigned to crossfader A. Consolidate renders it at cos(45 degrees), about -3 dB, and playback applies the crossfader again, so the part drops 3 dB. With Split Stereo Pan set to swap left and right, the render is swapped and then swapped back on playback, so the channels come out the wrong way round.

**Fix:** Set `o.xfade = 0` in `render_track`. Also reset `split_pan`, which is baked in and applied twice the same way.

### - [x] 1049. Freezing a track with automated sends bakes the return effects into the audio, and they are heard twice afterwards (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `render_track` leaves out Send lanes and clips' Send envelopes and mutes the returns; a frozen track's clips keep their Send envelopes (`Track::heard_envelopes`), so the returns still get them once.
- **To verify:** `engine::render_track_tests::a_track_render_leaves_the_mixer_out`, `app::app_tests::rendered_clips_play_what_was_heard`

`src/engine.rs:7518`: `render_track` zeroes `o.sends` but only removes the Volume and Pan lanes. Send lanes, and Send envelopes in clips, still feed the returns, which are not muted. Example: A track has a Send A automation lane into a reverb return. Freeze renders dry plus reverb. The frozen track keeps its Send lane, so the already reverberated audio goes through the reverb again.

**Fix:** Remove `AutoTarget::Send` lanes and clip envelopes too, or mute the returns as `stem_song` does.

### - [x] 1050. Freezing or bouncing a looping Session clip whose loop start isn't 0 gives audio that loops at the wrong place (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. A looping session clip renders its real loop (`session_loop`): the loop alone when it starts there, else the first pass and then the loop, with the rendered clip's loop start set to match.
- **To verify:** `engine::render_track_tests::a_loop_inside_the_clip_renders_as_it_plays`

`src/engine.rs:7549`: `render_session_clip` renders `clip.length` beats and folds the tail at that length, but the loop is `length - loop_start` beats long (see `clip_pos` and `emit_notes`). Example: A clip has length 8, start marker 2 and loop start 2, so it loops 6 beats. The render holds 8 beats: 2..8 and then 2..4. The bounced clip loops all 8, so it drifts against the other clips by 2 beats every pass.

**Fix:** Render one real loop pass (loop start to loop end), or the first pass plus the loop, and return matching loop markers.

### - [x] 1051. A frozen Session clip with a start marker skips its beginning (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Freeze and Bounce make their clip with one function (`rendered_clip`), which puts back everything the render went through already.
- **To verify:** `app::app_tests::rendered_clips_play_what_was_heard`

`src/app.rs:5423`: `render_session_clip` already starts the audio at the start marker, but Freeze's `to_clip` clones the clip and keeps `start_marker`, `loop_start`, `end_marker`, warp, transpose and envelopes. `bounced_audio` (:5526) resets all of these. Example: A Session clip has its start marker at beat 2. After Freeze, launching it starts 2 beats into a render that already began at beat 2, so beats 2 to 4 are never heard. A clip volume envelope is also applied twice.

**Fix:** Do the same resets in Freeze's `to_clip`.

### - [x] 1052. Sound card input never comes back after its device is unplugged (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. An input stream that ends is flagged and closed in `take_problems`, as an output is, so the app opens the input again; one that can't be opened is tried again every 3 seconds, said once.
- **To verify:** `engine::readout_tests` (the test of `take_problems`, extended); a try-out: unplug and replug a USB microphone

`src/engine.rs:6847`: The input stream's error handler only adds a message, so `input_stream` stays set and `input_open()` keeps saying true. `audio_input_tick` therefore never opens it again; the output has `output_lost` for this. Example: An armed audio track records from a USB microphone, which is unplugged and plugged in again. The input stays dead, and every later take is silent or empty until the track is disarmed so that the input closes, or the input is chosen again in Settings.

**Fix:** Flag a lost input in the handler, drop `input_stream` in `take_problems` and let the app reopen it.

### - [x] 1053. The audio output isn't reopened when its stream becomes invalid (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. One rule for both directions (`stream_gone`): `StreamInvalidated` ends a stream as `DeviceNotAvailable` does, so a new one is opened.
- **To verify:** the same test (`stream_gone`); a try-out: change the default output in Windows while playing

`src/engine.rs:7219`: Only `DeviceNotAvailable` counts as lost, but cpal 0.18 reports `StreamInvalidated` ("must be rebuilt") when Windows switches the default device, when WASAPI drops its resources and when a Mac's device changes sample rate. Example: Output is on the system default and the person makes their headphones the default in Windows. AbleCraft shows 'Audio output problem' and keeps playing through the old device. If WASAPI ends the stream with RESOURCES_INVALIDATED, there is no sound until the output is restarted by hand.

**Fix:** Treat `StreamInvalidated` as lost too, so `start_output` opens a new stream.

### - [x] 1054. Launching a scene doesn't cancel a clip that is only waiting to start (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `queue_row` takes back a clip that is only waiting to start when the new row has nothing for its track (and its slot has a Stop button).
- **To verify:** `engine::cycle14_tests::a_waiting_clip_can_be_taken_back`

`src/engine.rs:3455`: `queue_row` queues a stop only when `tr.playing.is_some()`, so a track that is idle but has a queued launch keeps it when the new row is empty there. `launch_scene` and `launch_row` both use it. Example: With 1-bar quantization, launch scene 1, then launch scene 2 before the bar line. Track B has a clip in scene 1 and nothing in scene 2. At the bar line scene 2 starts, and B's scene 1 clip starts with it.

**Fix:** Also queue the stop (or clear the queue) when `tr.queued` is set.

### - [x] 1055. Stop All Clips leaves clips that start anyway (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `stop_all_clips` takes back waiting launches and forgets the clips kept ready for the next Play, as `stop_track` does.
- **To verify:** `engine::cycle14_tests::a_waiting_clip_can_be_taken_back`

`src/engine.rs:3473`: It queues a stop only on tracks with `playing` set, so a launch still waiting for its quantization step goes ahead. It also keeps `resume`, which `stop_track` clears. Example: Click a clip on an idle track, then press Stop All Clips before the bar line: the clip still starts. Or stop the transport while clips play, press Stop All Clips, then Play: all the clips start again.

**Fix:** Stop tracks with a queued launch too, and set `tr.resume = None`, as `stop_track` does.

### - [x] 1056. A track's own Back to Arrangement button is undone by the next Play if it is pressed while stopped (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `back_to_arrangement_track` forgets the clip kept ready, as `back_to_arrangement` does.
- **To verify:** `engine::cycle14_tests::a_waiting_clip_can_be_taken_back`

`src/engine.rs:3493`: `back_to_arrangement_track` doesn't clear `tr.resume`, although `back_to_arrangement` does. `play()` then restarts the kept clip and sets `arr_off` again. Example: A Session clip plays and you press Stop. You click 'Back to Arr.' on that track in the Arrangement and press Play. The Session clip plays again instead of the arrangement.

**Fix:** Add `tr.resume = None`.

### - [x] 1057. A sidechained effect can keep the wrong key delay after devices are moved on its track (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. The keys' waits are worked out in one function (`key_lags`) also after every hand-over of the Set, not only when Delay Compensation's key changes.
- **To verify:** `engine::cycle14_tests::a_moved_keyed_effect_gets_its_keys_wait_anew`

`src/engine.rs:3864`: `sc_lag` is worked out only when the Delay Compensation key changes. That key holds the routing number and each track's total latency, and neither changes when devices are reordered. Adding a second keyed effect on the same track, or switching between sources already in use, has the same problem. Example: A bass track has a look-ahead limiter and then a compressor keyed by the kick, with a lag equal to the limiter's latency. Drag the compressor in front of the limiter. The total latency is unchanged, so `sc_lag` stays and the ducking comes late by the limiter's latency.

**Fix:** Recompute the lags after every sync that changes the device order or a sidechain source.

### - [x] 1058. An Envelope MIDI modulator never releases again after Stop is pressed while a note sounds (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `DevRt::notes_off` sets the modulator's held keys to none and lets a running envelope release.
- **To verify:** `engine::cycle14_tests::stop_forgets_the_keys_and_leaves_failed_devices_alone`

`src/engine.rs:6304`: `stop()` and `cut_notes` throw away the pending note-offs, but `notes_off` doesn't reset `mod_held` or `mod_stage`, so the count of held keys stays too high for good. Example: Envelope MIDI drives a filter cutoff. Press Stop in the middle of a note, then Play. Each note-off now brings the count down to 1 instead of 0, so the envelope stays at Sustain between notes until the device is made again.

**Fix:** In `DevRt::notes_off`, set `mod_held = 0` and move an active `mod_stage` to release.

### - [x] 1059. Hardware following MIDI clock starts early during a count-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `send_clock` counts as not running before beat 0, so Start and the ticks come when the Set starts.
- **To verify:** `engine::cycle14_tests::hardware_clock_stands_where_the_playhead_does`; a try-out with hardware

`src/engine.rs:3811`: `play_with_count_in` starts at a negative beat when the marker is at the Set's start, and `send_clock` treats any beat below 1e-6 as the start, sending Start and ticks at once. Waiting for other Network Sync copies (`play`) also gives a negative beat. Example: Record from bar 1 with a 2-bar count-in and a drum machine on MIDI clock. The drum machine starts with the count-in and stays 2 bars ahead of AbleCraft.

**Fix:** Hold Start and the ticks until the beat reaches 0.

### - [x] 1060. Hardware following MIDI clock runs up to a sixteenth behind when playback starts or jumps between sixteenths (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. After Song Position the ticks passed since that sixteenth are sent at once.
- **To verify:** `engine::cycle14_tests::hardware_clock_stands_where_the_playhead_does`

`src/engine.rs:3809`: Song Position is rounded down to a whole sixteenth, but `clock_acc` is set to 0 as if the playhead were on it. Example: Locate to beat 5.2 and press Play. The synth is told beat 5.0 and starts there, so it stays 0.2 beat (100 ms at 120 BPM) late until the next jump.

**Fix:** Start `clock_acc` with the ticks already passed since that sixteenth (`(beat * 4).fract() * 6`), or delay Continue to the next sixteenth.

### - [x] 1061. Plug-ins and bar-synced effects get the wrong bar after a time signature change (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. The transport told to devices takes its bar from `Song::bar_info` and its signature from `Song::sig_at`.
- **To verify:** `engine::cycle14_tests::plug_ins_are_told_the_bar_after_a_signature_change`

`src/engine.rs:4092`: The transport uses the Set's first signature (`sig_num`, `sig_den`, `bar_len`) and ignores `sig_changes`, which the metronome and launch quantization follow through `bar_info`. Example: A Set in 4/4 changes to 3/4 at bar 5. From there CLAP and VST3 plug-ins are told 4/4 with wrong bar starts, and Auto Pan's bar-long Beat Clock restarts off the bar lines.

**Fix:** Take the bar number, bar start and signature in force at `a0` from `song.bar_info` and the signature lookup in `model.rs`.

### - [x] 1062. Long notes end at the wrong time when the tempo changes while they sound (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. A sounding clip note keeps the beats it has left, counted down block by block at the tempo in force, and its end is turned into a frame in the block it falls in (`TrackRt::held`).
- **To verify:** `engine::cycle14_tests::a_note_ends_on_its_beat_when_the_tempo_changes`

`src/engine.rs:5254`: The note-off is fixed as a frame number at the note's start, using that block's tempo (`chase_notes`, :6598, does the same). A tempo lane, a scene tempo, Tempo Nudge or a tempo drag then moves the beat but not the note's end. Example: A 16-beat pad starts at 120 BPM and the tempo drops to 60 one beat later. The note-off comes 8 s after the start, about halfway through the note, and the rest is silent. Exports with a tempo lane do the same.

**Fix:** Keep the note's end in beats and turn it into a frame in the block where it falls.

### - [x] 1063. Exporting a loop range puts synced LFOs in the wrong phase (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. An export starts the session clock with the song position, as Play does.
- **To verify:** `engine::render_track_tests::an_export_follows_the_mixer_to_its_end`

`src/engine.rs:7368`: `export_by` sets `rt.beat = start` but leaves `rt.clock` at 0, and `modulate` uses the clock as the song position for synced LFOs and Shaper MIDI. `play()` sets `clock = beat`. Example: A synced LFO with a 4-beat cycle moves a filter. Export the loop from beat 6 to 14. The file starts at phase 0, while playing from beat 6 starts at half a cycle, so the sweep is inverted.

**Fix:** Set `rt.clock = start` as well.

### - [x] 1064. An export ignores where the crossfader stands (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `ExportOpts::xfader`: the app passes where its crossfader stands to every export, stem and assistant's export.
- **To verify:** `engine::render_track_tests::an_export_follows_the_mixer_to_its_end`

`src/engine.rs:7359`: The offline engine always uses `xfader: 0.5`, and the position is kept only in the app, so neither `Song` nor `ExportOpts` carries it. Example: The crossfader is fully at A, so tracks on B are silent and tracks on A are at full level. In the export both groups play at -3 dB, and the B tracks are heard.

**Fix:** Pass the crossfader position into `export_by`, or keep it in the Set.

### - [x] 1065. A note can hang when a MIDI effect rack's key zone is edited while the note is held (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. Each chain of a MIDI effect rack remembers which pitches it let in (`ChainRt::let_in`), and their note-offs get through whatever its zone is now; #569 had fixed only audio racks.
- **To verify:** `engine::cycle14_tests::racks_of_midi_effects_end_notes_and_send_controls`

`src/engine.rs:6376`: `apply_midi_rack` filters note-offs by the chain's key range as well as note-ons. `process_rack` lets every note-off through for this reason (#569). Example: Hold C3 through a MIDI effect rack whose chain covers C2 to C4, drag the zone's low end to D3, then release the key. The note-off is dropped and the synth plays on until Stop.

**Fix:** Let through the note-offs of notes the chain let in, whatever the zone is now.

### - [x] 1066. CC Control, MPE Control and MIDI Monitor do nothing inside a rack (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. CC Control, MPE Control and MIDI Monitor work inside racks, with the same functions as on a track (`cc_control_msgs`, `mpe_control`, `monitor_notes`): in a chain for the devices after them there, in a rack of MIDI effects for the track's.
- **To verify:** `engine::cycle14_tests::racks_of_midi_effects_end_notes_and_send_controls`

`src/engine.rs:6502`: A track handles these three kinds itself (:4503 to :4527), but `process_rack` and `apply_midi_rack` (:6388) send them to `midi_fx_apply`, which has no case for them. `chain_ok` lets them be added there. Example: Put CC Control in front of a synth in an instrument rack and turn Mod Wheel up. The synth never gets CC 1. A MIDI Monitor in the same chain stays empty.

**Fix:** Handle them in rack chains too, or refuse them in `chain_ok`.

### - [x] 1067. Pressing Stop can crash AbleCraft after an instrument has failed (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `DevRt::notes_off` skips a device that failed, and catches and counts a panic in one that fails there; #575 had guarded only the call in `sync_devices_from`.
- **To verify:** `engine::cycle14_tests::stop_forgets_the_keys_and_leaves_failed_devices_alone`

`src/engine.rs:6306`: `notes_off` calls `all_notes_off` on every instrument, including those already marked `faulted`, with no panic guard. `stop`, `cut_notes` and `sync_with` run it on the interface's thread. The same call in `sync_devices_from` is guarded (#575). Example: An instrument panics while playing and is switched off. The person presses Stop, its broken state panics again in `all_notes_off`, and the window's thread goes down with unsaved work.

**Fix:** Skip faulted devices, and catch and count a panic as that code does.

### - [x] 1068. Playing a clip with note expression asks for memory on the audio thread every block (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. `expressions_at` gives the notes one after another without a list, and the lists it fills have their room from `TrackRt::new`.
- **To verify:** `engine::cycle14_tests::note_expression_asks_for_no_memory`

`src/engine.rs:4601`: `model::expressions_at` collects into a new `Vec` each time for instruments that take per-note expression. `note_expr` and `live_expr` also start without room and grow in the callback. Example: A clip with drawn MPE bends plays on an instrument that takes per-note expression. The callback allocates and frees about 750 times a second for each such track, which can cause dropouts and breaks the project's rule that the audio thread never allocates.

**Fix:** Return an iterator (or fill `tr.note_expr` in place) and reserve room in `TrackRt::new`.

### - [x] 1069. A modulator cancels the automation of the control it is mapped to, and two modulators on one control don't add up (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. A modulator moves its control around the value in force this block (the automation, else the setting), and modulators on one control add up; the mixer's volume and pan and Main's too. The comment that said a modulator takes over from the mixer's automation described the old behaviour, not a wish; no recorded sound changed.
- **To verify:** `engine::cycle14_tests::modulators_add_to_the_value_in_force`

`src/engine.rs:2736`: `modulate` starts from the Set's static value, not the automated one, and each modulator writes `base + its own value` over the last (`mod_vol` and `mod_pan` too). A comment in `mix_out` says this is meant for the mixer, so check that first. Example: A filter cutoff has a drawn sweep and a small LFO mapped to it. The sweep is not heard: the cutoff only wobbles around the knob's stored position. Add a second LFO and only the last one in the chain has any effect.

**Fix:** Start from the value in force this block and add up the modulators on each target.

### - [x] 1070. A new instrument never gets CC Control's settings (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. When the instruments that play on a track change (which, or whether they are on), its CC Controls forget what they sent and send everything again.
- **To verify:** `engine::cycle14_tests::a_new_instrument_gets_cc_controls_settings`

`src/engine.rs:5302`: `cc_control_msgs` sends a value only when it differs from the one last sent, and `cc_sent` is not cleared when the track's instrument is replaced or switched back on. Example: CC Control holds Mod Wheel at 100 in front of a synth. Swap the synth for another. The new one plays with mod wheel 0 until the knob is moved, but sounds different again after the Set is reopened.

**Fix:** Clear `cc_sent` when the instruments after the device change, so everything is sent again.

### - [x] 1071. A cued track inside a group is heard too early on a separate cue output when the group has devices with latency (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. The cue output has a wait line per track (`cueline`), as long as its sends' wait.
- **To verify:** `engine::cycle14_tests::a_cued_track_in_a_group_waits_with_the_rest`

`src/engine.rs:4238`: The cue takes `tr.buf` after the track's own wait, which lines it up with the group's input, not with Main. The sends get the missing wait (`pdc.send`), but the cue doesn't. Example: A group has a limiter with 5 ms look-ahead, and Cue Out is set to 3/4. Cue a track in the group together with one outside it. The grouped one comes 5 ms early.

**Fix:** Delay the cue signal by `pdc.send[ti]` too.

### - [x] 1072. Switching a track off with its Track Activator doesn't silence a hardware synth it plays (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. A track switched off starts no notes on its MIDI To port or External Instrument and lets go of the ones sounding there.
- **To verify:** `engine::cycle14_tests::a_switched_off_track_silences_its_hardware_synth`

`src/engine.rs:4537`: The notes for MIDI To an external port are sent without looking at `t.mute`, which only `mix_out` reads, for the track's audio. Example: A MIDI track has MIDI To set to a hardware synth that is heard through its own speakers or mixer. Click the Track Activator off during playback: the synth plays on as if nothing happened.

**Fix:** While the track is muted, send no new notes to the port and let go of the ones sounding there.
