# Code review findings: Audio engine

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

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
- **Validation 2026-12-30 (separate reviewer), partial:** The code is right by reading and the Freeze half is proven (the test fails without the call in `freeze_track`), but the Export half has no test: without the call before `export_with` (src/app.rs:5109) the whole suite passes. To fix: test the stand-in patch through an export, stems and a bounce too. A try-out with a real VST3 is also still to do.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `keep_hosted_states` takes every running plug-in's patch into the Set, and into the Set Undo goes back to, before each export, stem export, freeze and bounce. 2026-12-30 16:56 UTC: A test for the export, the stems and both bounces, with a stand-in plug-in whose patch is heard (`App::export_to` is the export apart from its dialog).
- **To verify:** `app::app_tests::freeze_keeps_the_plug_ins_patch_as_it_is`, `app::app_tests::exports_and_bounces_play_the_plug_ins_patch_as_it_is` (with a stand-in patch); the try-out with a real VST3 in docs/TRY-OUTS.md

`src/app.rs:5397`: `freeze_track` and `export_now` take the Set as it is, but a plug-in's current state only reaches the Set through `take_hosted_states`, which runs on saving. The offline engine then loads the state from the last save. Example: Load a VST3 synth, pick a patch in its own window and press Freeze without saving first. The render plays the plug-in's default patch. The running plug-in is dropped with the track's devices, so Unfreeze brings back the default patch and the chosen one is gone. Export Audio also plays the old patch.

**Fix:** Call `take_hosted_states` before every export, freeze and bounce, and before the original is kept in `frozen`.

### - [x] 1048. Freezing, bouncing or consolidating a track assigned to crossfader A or B makes it 3 dB quieter (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The fix works (a temporary test with both sides panned left failed without it), but the named test proves only the crossfader half: without `o.split_pan = false` (src/engine.rs:7738) the whole suite passes, because its split pan (1, -1) only swaps two equal sides. To fix: use pan_l = pan_r = -1 at src/engine.rs:11722.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `render_track` leaves out the crossfader assignment and Split Stereo Pan, which playback applies. 2026-12-30 16:56 UTC: The test pans both sides left, so it fails without the Split Stereo Pan half too.
- **To verify:** `engine::render_track_tests::a_track_render_leaves_the_mixer_out`

`src/engine.rs:7510`: `render_track` resets volume, pan, sends and group but not `xfade`, and an offline `Rt` starts with `xfader: 0.5`, so `mix_out` multiplies by cos(45°). The frozen track keeps its assignment, so the crossfader is applied again on playback. Example: Assign a track to A with the crossfader fully at A and press Freeze. The render is at 0.707 gain, so the frozen track plays 3 dB lower than before.

Also found by the review of part 5 (`src/editops.rs:953`): Consolidated audio gets the track's crossfader assignment and Split Stereo Pan twice. `render_audio_range` / `render_track` reset volume, pan, sends and output, but leave `xfade`, `split_pan`, `pan_l` and `pan_r` on the rendered track. The offline engine's crossfader sits at 0.5. Fix: set `xfade = 0` and `split_pan = false` on the rendered track, best in `render_track` so Freeze is covered too. Example: A track is assigned to crossfader A. Consolidate renders it at cos(45 degrees), about -3 dB, and playback applies the crossfader again, so the part drops 3 dB. With Split Stereo Pan set to swap left and right, the render is swapped and then swapped back on playback, so the channels come out the wrong way round.

**Fix:** Set `o.xfade = 0` in `render_track`. Also reset `split_pan`, which is baked in and applied twice the same way.

### - [x] 1052. Sound card input never comes back after its device is unplugged (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Test `engine::audio_problem_tests::missing_audio_devices_are_reported` fails without the closing of a lost input, but nothing shows it opening again: the try every 3 seconds (src/app.rs:7181) can be taken out with the whole suite passing. It needs the try-out with a USB microphone unplugged and plugged in again, or a test of the retry rule.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. An input stream that ends is flagged and closed in `take_problems`, as an output is, so the app opens the input again; one that can't be opened is tried again every 3 seconds, said once. 2026-12-30 16:56 UTC: A test of the try every 3 seconds, with a stand-in for the input.
- **To verify:** `engine::audio_problem_tests::missing_audio_devices_are_reported`, `app::app_tests::a_lost_input_is_tried_again`; the try-out with a USB microphone in docs/TRY-OUTS.md

`src/engine.rs:6847`: The input stream's error handler only adds a message, so `input_stream` stays set and `input_open()` keeps saying true. `audio_input_tick` therefore never opens it again; the output has `output_lost` for this. Example: An armed audio track records from a USB microphone, which is unplugged and plugged in again. The input stays dead, and every later take is silent or empty until the track is disarmed so that the input closes, or the input is chosen again in Settings.

**Fix:** Flag a lost input in the handler, drop `input_stream` in `take_problems` and let the app reopen it.

### - [x] 1063. Exporting a loop range puts synced LFOs in the wrong phase (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The fix works (a temporary test with a 4-beat LFO from beat 6 failed without it), but the named test passes without `rt.clock = start` (src/engine.rs:7585), as does the whole suite: its LFO turns once a beat and the range starts on beat 3, so the phase is the same either way. To fix: set sync_rate to 4 beats (index 11) in that test, or start the range off the cycle.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. An export starts the session clock with the song position, as Play does. 2026-12-30 16:56 UTC: The test's LFO turns every 4 beats, so the range starts off its cycle.
- **To verify:** `engine::render_track_tests::an_export_follows_the_mixer_to_its_end`

`src/engine.rs:7368`: `export_by` sets `rt.beat = start` but leaves `rt.clock` at 0, and `modulate` uses the clock as the song position for synced LFOs and Shaper MIDI. `play()` sets `clock = beat`. Example: A synced LFO with a 4-beat cycle moves a filter. Export the loop from beat 6 to 14. The file starts at phase 0, while playing from beat 6 starts at half a cycle, so the sweep is inverted.

**Fix:** Set `rt.clock = start` as well.

### - [x] 1066. CC Control, MPE Control and MIDI Monitor do nothing inside a rack (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The fix works in both kinds of rack (CC Control and MIDI Monitor in an instrument rack checked with a temporary test; MPE Control by reading), but the named test covers only a rack of MIDI effects: without the handling in `process_rack`, the example of the finding, the whole suite passes. To fix: also test CC Control and MIDI Monitor before an instrument in a rack chain.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. CC Control, MPE Control and MIDI Monitor work inside racks, with the same functions as on a track (`cc_control_msgs`, `mpe_control`, `monitor_notes`): in a chain for the devices after them there, in a rack of MIDI effects for the track's. 2026-12-30 16:56 UTC: A test of CC Control and MIDI Monitor before an instrument in a rack's chain.
- **To verify:** `engine::cycle14_tests::racks_of_midi_effects_end_notes_and_send_controls`, `engine::cycle14_tests::a_racks_instrument_hears_the_control_devices_before_it`

`src/engine.rs:6502`: A track handles these three kinds itself (:4503 to :4527), but `process_rack` and `apply_midi_rack` (:6388) send them to `midi_fx_apply`, which has no case for them. `chain_ok` lets them be added there. Example: Put CC Control in front of a synth in an instrument rack and turn Mod Wheel up. The synth never gets CC 1. A MIDI Monitor in the same chain stays empty.

**Fix:** Handle them in rack chains too, or refuse them in `chain_ok`.
