# AbleCraft: fixed and verified

Every review finding whose fix is in and has been shown to work, with how it was shown. The
findings still open, fixed in part or fixed but not yet verified are in [`ISSUES(106).md`](ISSUES(106).md);
the rules for both lists are there, under "How findings are tracked".

A finding moves here only once a test, a CI run or a try-out shows its fix works (or, for a
comment or text change, a reading of the diff shows it, said so in its row). Its number stays
the same, and its full write-up stays in git history under `review/`. A finding that comes back
is added to `ISSUES(N).md` under a new number that names the old one.

On 2026-12-11 this list holds 484 findings: 30 High, 226 Medium and 227 Low.

**Verified** is when the fix was shown to work; where no date was written down, it is the time
of the commit that took the finding off the open list (named after it).

## Audio engine (63)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 1 | High | A panic in a worker thread freezes the audio thread for good | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_panicking_device_never_stops_the_audio` |
| 17 | High | The arrangement loop drops notes on its first beat | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `the_arrangement_loop_plays_its_first_beat_every_time` |
| 204 | High | Recording plays at the wrong speed and pitch when input and output rates differ | 2026-12-04 07:33 | 2026-12-06 01:37, `8365079` | Test `an_input_at_another_rate_is_converted` |
| 227 | High | Device code outside the worker pool is still not guarded against panics | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `a_panicking_device_never_stops_the_audio`, `an_instrument_failing_on_a_note_is_switched_off` |
| 18 | Medium | Long recordings reallocate the take on the audio thread | 2026-12-09 08:32 | 2026-12-09 17:49 | Test `engine::take_chunk_tests::a_long_take_fills_chunks_made_ahead`, checked to fail with a new chunk made in the callback each time; the spares kept every frame are #487's (in this list) |
| 22 | Medium | An Arpeggiator switched off and on keeps released keys and bursts notes |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 203 | Medium | A delay or reverb can switch itself off before its echo comes out |  | 2026-12-07 21:40, `eece927` | Test `an_echo_waits_for_its_first_repeat` |
| 206 | Medium | Notes hang when a pitch-changing MIDI effect changes while a key is held |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 207 | Medium | Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock | 2026-12-08 15:20 | 2026-12-09 17:49 | Test `engine::rack_chain_keep_tests::deleting_a_chain_keeps_the_others_devices`, checked to fail with chains matched by place |
| 208 | Medium | Export, freeze and bounce are cut short or padded when the Set has a tempo lane | 2026-12-08 13:49 | 2026-12-09 17:49 | Test `engine::tempo_lane_render_tests::renders_follow_the_tempo_lane`, checked to fail with export and track renders sized by the Set's tempo |
| 209 | Medium | Automation and modulators on a return track's devices do nothing |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_returns_devices_follow_automation_and_modulators` |
| 210 | Medium | An Arpeggiator Gate above 100 % makes repeated notes shorter |  | 2026-12-05 17:48, `20a6dd8` | Test `a_long_arpeggiator_gate_never_cuts_the_next_note` |
| 211 | Medium | MIDI Echo sends note-offs for echoes that never sounded, cutting later notes |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 212 | Medium | Devices on the Main track get automation late, no modulators and no sidechain |  | 2026-12-05 23:43, `2ad3cf7` | Test `mains_devices_get_modulators_and_their_sidechain` |
| 213 | Medium | Muting a chain in a MIDI Effect Rack while notes play leaves notes hanging |  | 2026-12-05 17:48, `20a6dd8` | Test `midi_effects_changed_mid_note_leave_nothing_hanging` |
| 221 | Medium | Starting just past the loop end fires up to a beat of notes at once | 2026-12-04 07:33 | 2026-12-06 01:53, `83e8dc5` | Test `a_wrap_from_past_the_loop_end_fires_no_burst` |
| 225 | Medium | A device that panics every block panics hundreds of times a second, and nobody is told | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `an_instrument_failing_on_a_note_is_switched_off` |
| 316 | Medium | A device inside a rack chain that panics is never switched off | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_panicking_device_never_stops_the_audio` |
| 319 | Medium | A slower tempo just past the loop end can still skip the loop's first note | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `the_loop_start_plays_when_the_tempo_drops_past_the_end` |
| 330 | Medium | The fix for #319 never takes effect: the loop-end flag is cleared before the wrap | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `engine::the_loop_start_plays_when_the_tempo_drops_past_the_end`, checked to fail without the fix |
| 332 | Medium | A playing clip stops when a copy with the same id is added before it | 2026-12-04 15:43 | 2026-12-06 01:37, `8365079` | Test `a_renumbered_clip_plays_on_and_a_look_alike_does_not` |
| 343 | Medium | An instrument that panics on a note or a modulator update is never switched off | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `an_instrument_failing_on_a_note_is_switched_off` |
| 344 | Medium | Switching off a crashed device can crash the interface | 2026-12-04 15:43 | 2026-12-06 01:53, `83e8dc5` | Test `a_device_failing_on_reset_is_retried_once` |
| 346 | Medium | After the output device changes rate, the Groove Pool is applied twice | 2026-12-04 15:43 | 2026-12-07 01:41, `b0988b6` | Test `a_new_output_rate_keeps_midi_out_and_the_groove` |
| 353 | Medium | The loop-end flag can outlive its block and fire a burst of notes on a later wrap | 2026-12-05 15:30 | 2026-12-06 01:53, `83e8dc5` | Test `a_wrap_from_past_the_loop_end_fires_no_burst` |
| 462 | Medium | MIDI Echo allocates on the audio thread as it remembers its echoes |  | 2026-12-07 01:41, `b0988b6` | Test `midi_echo_remembers_without_allocating` |
| 469 | Medium | A drum pad or kit-return effect that outputs NaN silences the kit for good |  | 2026-12-07 01:41, `b0988b6` | Test `a_nan_from_a_pad_effect_leaves_the_kit_playing` |
| 471 | Medium | 'N Bars' launches follow the wrong bars while the arrangement loop is on |  | 2026-12-07 01:41, `b0988b6` | Test `bar_quantization_follows_the_playhead_in_a_loop` |
| 472 | Medium | Switching off a whole rack leaves notes held by a Latch, Arpeggiator, Note Length or Echo inside it |  | 2026-12-07 01:41, `b0988b6` | Test `a_rack_switched_off_lets_go_of_its_latched_notes` |
| 484 | Medium | Recorded and monitored input can be seconds old after the engine stops reading for a while (#21's fix) | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `frames_pass_between_threads_in_order`, checked to fail with the fix taken out |
| 485 | Medium | An External Audio Effect on a return track or Main passes its sound through dry | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `an_external_effect_on_a_return_or_main_goes_out`, checked to fail with the fix taken out |
| 486 | Medium | A modulator on Main aimed at Main's own volume or pan does nothing | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `a_modulator_on_main_moves_mains_volume`, checked to fail with the fix taken out |
| 487 | Medium | Recording still asks for memory on the audio thread when the window draws slowly (#18 again) | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `room_is_made_for_each_armed_track`, checked to fail with the fix taken out |
| 5 | Low | The worker pool allocates on the audio thread every block | 2026-12-04 05:42 | 2026-12-07 13:12, `eb0e180` | Test `the_pool_asks_for_no_memory` |
| 19 | Low | The worker threads are started on the audio thread | 2026-12-08 01:24 | 2026-12-09 17:49 | Test `engine::pool_handover_tests::worker_threads_are_started_off_the_audio_thread`, checked to fail with the pool made in the callback |
| 23 | Low | Launching a scene with a tempo clones the whole Set under the lock | 2026-12-08 01:24 | 2026-12-09 17:49 | Test `app::app_tests::a_scene_tempo_is_handed_over_before_the_launch`, checked to fail with each half taken out: without `settle_edits` before the launch, and with the engine copying the Set for a tempo already there |
| 24 | Low | A Hi-Quality effect on a wider bus allocates on the audio thread | 2026-12-08 01:24 | 2026-12-09 17:49 | Test `oversample::wide_bus_tests::the_widest_bus_plays_without_asking_for_memory`, checked to fail with room made only for the prepared channels |
| 25 | Low | The FFT quietly takes a lock, or skips the transform, on bad input | 2026-12-08 01:24 | 2026-12-09 17:49 | Tests `fft::misuse_tests` (debug builds: the two checks) and `a_release_build_answers_misuse_safely` (release builds, as CI tests: a short buffer comes back silent, a small scratch still transforms), each checked to fail with its part of the fix taken out |
| 214 | Low | Changing a track's MIDI To port during a note leaves it stuck on the old synth |  | 2026-12-05 17:48, `20a6dd8` | Test `notes_sent_out_always_end` |
| 215 | Low | Launching a scene also launches deactivated clips |  | 2026-12-05 17:48, `20a6dd8` | Test `a_scene_launch_skips_deactivated_clips` |
| 216 | Low | A return track's sends to other returns are silently dropped |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_return_sends_on_to_later_returns_only` |
| 217 | Low | Exporting the loop range leaves out notes that began before the loop | 2026-12-05 16:05 | 2026-12-06 01:57, `d1496dd` | Test `a_loop_export_chases_a_note_begun_before_it` |
| 345 | Low | A crashed device still counts its latency, so its track is out of time | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | Test `a_failed_device_or_rack_holds_nothing_back` |
| 350 | Low | Play can start a clip that was deactivated while the transport was stopped | 2026-12-04 15:43 | 2026-12-06 01:53, `83e8dc5` | Test `play_does_not_resume_a_deactivated_clip` |
| 355 | Low | A different clip with the same name, length and note count takes over the playing one mid-clip | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `a_renumbered_clip_plays_on_and_a_look_alike_does_not` |
| 357 | Low | A device whose `reset()` keeps panicking is retried on every edit, uncounted | 2026-12-05 15:30 | 2026-12-06 01:53, `83e8dc5` | Test `engine::a_device_failing_on_reset_is_retried_once`, checked to fail without the fix |
| 358 | Low | A crashed rack keeps running while Delay Compensation counts it as 0 | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | Test `a_failed_device_or_rack_holds_nothing_back` |
| 473 | Low | A Repeat clip with '1 Bar' quantization retriggers every 4 beats, not every bar |  | 2026-12-07 01:41, `b0988b6` | Test `a_repeat_clip_retriggers_on_the_bars` |
| 474 | Low | Note-offs from a timed MIDI effect being switched off can come after a later note-on |  | 2026-12-07 01:41, `b0988b6` | Test `let_go_note_offs_come_first` |
| 488 | Low | `keep_pool` can start and then tear down a second worker pool for nothing | 2026-12-09 08:32 | 2026-12-09 17:49 | Test `engine::pool_twice_tests::a_pool_asked_for_twice_is_made_once`, corrected to tell pools apart by their workers' channels (it compared the slot holding the pool, so it could not fail), then checked to fail without the skip |
| 569 | Medium | A muted or soloed-out chain in an instrument rack leaves notes hanging (#213 again) | 2026-12-11 09:30 | 2026-12-11 09:30 | Test `a_muted_rack_chain_lets_go_of_its_notes`, checked to fail with the fix taken out |
| 570 | Low | A Hi-Quality effect hands its inner effect stale or zero sidechain channels | 2026-12-11 09:30 | 2026-12-11 09:30 | Test `a_mono_key_reaches_the_inner_effect_as_one_channel`, checked to fail with the fix taken out |
| 571 | Medium | Routing between tracks asks for memory on the audio thread every block (#20's fix doesn't cover it) | 2026-12-11 09:30 | 2026-12-11 09:30 | Test `playing_asks_for_no_memory` (now with a routed Set: Audio To, Audio From and a sidechain in a rack); a memory request put back on either routing path is caught |
| 572 | Low | Moving Track Delay, or a device's latency changing, reallocates delay lines on the audio thread | 2026-12-11 09:30 | 2026-12-11 09:30 | Test `moving_track_delay_asks_for_no_memory`, checked to fail with the fix taken out |
| 573 | Medium | A sidechain on an effect inside a rack chain is ignored | 2026-12-11 09:30 | 2026-12-11 09:30 | Test `a_rack_chain_effect_gets_its_sidechain`, checked to fail with the fix taken out |
| 575 | Low | A panic in `all_notes_off` when an instrument is switched off isn't counted | 2026-12-11 09:30 | 2026-12-11 | Test `a_panic_switching_off_an_instrument_is_counted`, checked to fail with the fix taken out |
| 576 | Low | `Rng` seeded with 0 stays at 0 for good | 2026-12-11 09:30 | 2026-12-11 09:30 | Test `a_zero_seed_still_varies`, checked to fail with the fix taken out |
| 577 | Medium | A muted rack chain leaves a Chord effect's added notes hanging (#569's fix doesn't cover it) | 2026-12-11 08:40 | 2026-12-11 08:40 | Test `a_muted_chain_lets_go_of_a_chords_tones`, checked to fail with the fix taken out |
| 580 | Low | Changing Track Delay can still ask for memory on the audio thread (#572's fix doesn't cover it) | 2026-12-11 08:40 | 2026-12-11 08:40 | Test `moving_track_delay_asks_for_no_memory`, checked to fail with the fix taken out |
| 581 | Medium | A delay line going from one channel to two can panic on the audio thread (from #572's fix) | 2026-12-11 08:40 | 2026-12-11 08:40 | Test `moving_track_delay_asks_for_no_memory`, checked to fail with the fix taken out |
| 20 | Medium | Many more allocations on the audio thread every block | 2026-12-11 08:40 | 2026-12-11 08:40 | Test `playing_asks_for_no_memory` (a memory request put back makes it fail), with its routed Set for #571, and `moving_track_delay_asks_for_no_memory` for the delay lines (#572, #580) |
| 578 | Low | Lifting the sustain pedal while a rack chain is muted doesn't reach its instrument (#569's fix doesn't cover it) | 2026-12-11 08:40 | 2026-12-11 13:12 | Test `engine::routing_engine_tests::a_muted_chain_hears_the_pedal_lifted`, checked to fail with the fix taken out (a note held only by the pedal still sounds after unmuting) |
| 579 | Low | An effect in a rack chain gets its sidechain key without Delay Compensation (#573's fix doesn't cover it) | 2026-12-11 08:40 | 2026-12-11 13:12 | Test `engine::routing_engine_tests::a_chain_compressor_ducks_on_time`, checked to fail with the fix taken out (the chain's compressor, given the raw key, ducked 10 blocks of 8 samples early) |

## Security and network (32)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 26 | High | One forged Network Sync packet stops playback | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `messages_go_there_and_back` |
| 2 | Medium | Network Sync takes gossiped addresses without limit or check | 2026-12-05 16:46 | 2026-12-06 01:53, `83e8dc5` | Test `gossip_is_local_only_and_bounded` |
| 27 | Medium | One packet freezes the session's tempo for good |  | 2026-12-05 17:48, `20a6dd8` | Test `packets_are_bounded_and_bars_of_other_lengths_agree` |
| 193 | Medium | Copies with different time signatures never get in step and keep nudging each other's speed |  | 2026-12-05 17:48, `20a6dd8` | Test `packets_are_bounded_and_bars_of_other_lengths_agree` |
| 194 | Medium | An assistant can put instruments and MIDI effects where the interface would not |  | 2026-12-07 01:41, `b0988b6` | Test `devices_go_where_the_interface_puts_them` |
| 361 | Medium | Nothing limits how many devices or notes an assistant adds in one call |  | 2026-12-07 01:41, `b0988b6` | Test `one_call_cant_flood_the_set` |
| 362 | Medium | A device an assistant adds to a frozen track is lost at Unfreeze |  | 2026-12-05 17:48, `20a6dd8` | Test `edits_take_only_what_they_need` |
| 468 | Medium | A forged Network Sync stamp can still freeze the tempo, and now also cuts honest copies off (#27 again) |  | 2026-12-07 01:41, `b0988b6` | Test `a_forged_stamp_neither_freezes_nor_cuts_off` |
| 480 | Medium | A joining copy whose first message arrives before it hears the session still switches it to its tempo (#192 again) |  | 2026-12-07 21:40, `eece927` | Test `a_joining_copy_cant_switch_the_session` |
| 493 | Medium | At the 'Play & navigate' level an assistant can edit the Set through `view.take_lanes` | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `view_commands_that_edit_or_save_need_more`, checked to fail with the fix taken out |
| 494 | Medium | At the 'Play & navigate' level an assistant can change the person's saved settings through View zoom | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `view_commands_that_edit_or_save_need_more`, checked to fail with the fix taken out |
| 495 | Medium | `set_clip_notes` takes any clip length and any note start or length | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `an_assistant_builds_and_exports_a_song`, checked to fail with the fix taken out |
| 7 | Low | A symbolic link in the MCP folder leads outside it |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_link_inside_the_folder_is_refused` |
| 31 | Low | The MCP server accepts `Origin: null` and a missing Host |  | 2026-12-05 23:43, `2ad3cf7` | Test `null_origins_and_missing_hosts_are_refused` |
| 32 | Low | A link in the Automation folder lets screenshots be written outside it |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_link_inside_the_folder_is_refused` |
| 125 | Low | The single-instance listener can be stalled or made to use up memory | 2026-12-05 22:43 | 2026-12-07 01:41, `b0988b6` | Test `idle_connections_dont_stop_the_hand_overs` |
| 126 | Low | On Windows, another user can take over AbleCraft's hand-over pipe | 2026-12-08 16:38 | 2026-12-09 18:03 | Tests `single::pipe_secret_tests::the_secret_is_random_and_kept` (the pipe is named with the secret) and the new `each_home_gets_its_own_secret` (from the system's random source), each checked to fail with its part of the fix taken out |
| 199 | Low | At the Edit level an assistant can record from the microphone, which the permission text does not say |  | 2026-12-05 23:43, `2ad3cf7` | Test `every_action_has_a_level_or_is_held_back` |
| 200 | Low | The Allow window describes `file.new` as writing a file, but it replaces the open Set |  | 2026-12-05 23:43, `2ad3cf7` | Test `new_set_by_command_is_described_as_replacing` |
| 201 | Low | An assistant can still focus the browser search box through `navigate.browser` |  | 2026-12-05 23:43, `2ad3cf7` | Test `every_action_has_a_level_or_is_held_back` |
| 365 | Low | MCP tools count bars from 1 in `live_state` and from 0 everywhere else | 2026-12-05 16:46 | 2026-12-07 01:41, `b0988b6` | Test `live_state_counts_bars_from_zero` |
| 366 | Low | An MCP export that outlasts the HTTP wait keeps rendering and blocks every later export | 2026-12-05 16:46 | 2026-12-06 01:57, `d1496dd` | Test `an_export_past_its_deadline_stops` |
| 367 | Low | `set_tempo_key` turns any scale word other than 'minor' into major |  | 2026-12-05 17:48, `20a6dd8` | Test `edits_take_only_what_they_need` |
| 446 | Low | `app.command` answers 'unknown command' for commands that exist but can't run here | 2026-12-05 16:46 | 2026-12-09 18:03 | Test `control::command_answer_tests::a_known_command_is_not_called_unknown`, checked to fail with every failure called unknown (the answer moved into `command_answer` for it, same behaviour) |
| 458 | Low | Eight idle connections still stop the single-instance listener for good |  | 2026-12-07 01:41, `b0988b6` | Test `idle_connections_dont_stop_the_hand_overs` |
| 463 | Low | Network Sync drops gossiped addresses on VPNs and LANs with public addresses |  | 2026-12-07 01:41, `b0988b6` | Test `gossip_keeps_vpn_and_same_subnet_addresses` |
| 466 | Low | Every MCP message, read-only ones too, makes the next edit run the full Set check |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 496 | Low | `run_command` reports success for commands that did nothing | 2026-12-09 14:20 | 2026-12-09 18:40 | Test `keys_and_commands_act_only_where_they_belong`, checked to fail with the fix taken out |
| 497 | Low | `wait_for_change` ends on an assistant's own edits, not only the person's | 2026-12-09 14:20 | 2026-12-09 18:40 | Test `a_wait_ends_on_the_persons_edits_only`, checked to fail with the fix taken out |
| 498 | Low | The MCP server refuses a valid token when the client writes 'bearer' in another case | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `view_commands_that_edit_or_save_need_more`, checked to fail with the fix taken out |
| 500 | Low | Requests queued when the MCP server restarts get a 504 timeout instead of a clear refusal | 2026-12-09 14:20 | 2026-12-09 18:03 | Test `mcp_live::restart_tests::queued_requests_are_refused_when_the_server_restarts` (new: a request queued over HTTP, then a new token), checked to fail with the server dropped with its queue |
| 8 | Info | Anyone on the network can change tempo and start/stop | 2026-12-08 16:38 | 2026-12-11 14:24 | A text change: reading the code on 2026-12-11 shows NET_SYNC_OPEN ('There is no pairing or password: ... any device on the same network can change the tempo, and with Start/Stop Sync start and stop playback') shown under the Network Sync setting |

## MIDI (7)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 30 | Medium | Sending MIDI out can stall the audio thread, and its queue has no limit | 2026-12-08 01:24 | 2026-12-09 18:03 | Test `engine::midi_out_queue_tests::a_stuck_port_drops_messages_without_waiting` (no memory asked for, the queue full and the rest dropped), checked to fail with the list of notes sent out left to grow; the queue's limit is in its type (`SyncSender`, made by `sync_channel(QUEUE)`) |
| 360 | Medium | With EXT sync on, an external MIDI Start, Stop or Continue waits for the next redraw |  | 2026-12-05 23:43, `2ad3cf7` | Test `transport_messages_wake_the_window` |
| 438 | Medium | Quitting or turning the audio engine off leaves notes sounding on an external synth | 2026-12-05 16:05 | 2026-12-09 18:03 | Tests `app::app_tests::engine_off_and_quit_end_notes_sent_out` (new: turning the engine off and quitting) and `engine::routing_engine_tests::notes_sent_out_always_end`, checked to fail with each of the three parts taken out |
| 459 | Medium | Every Stop sends Sustain Off and All Notes Off to every MIDI output port |  | 2026-12-07 01:41, `b0988b6` | Test `notes_sent_out_always_end` |
| 460 | Medium | Reopening the output at another sample rate leaves notes hanging on an external synth |  | 2026-12-07 01:41, `b0988b6` | Test `a_new_output_rate_keeps_midi_out_and_the_groove` |
| 470 | Medium | After the output changes sample rate, MIDI clock out stops |  | 2026-12-07 01:41, `b0988b6` | Test `a_new_output_rate_keeps_midi_out_and_the_groove` |
| 492 | Medium | All Notes Off from a keyboard leaves channel 1's notes and earlier notes on a channel held, and cuts other channels' notes | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `all_notes_off_ends_every_note_of_its_channel`, checked to fail with the fix taken out |

## Interface (108)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 68 | High | Every save and autosave holds the audio lock while plug-ins give their state | 2026-12-04 05:42 | 2026-12-07 13:34, `4c07b09` | Test `saving_doesnt_wait_for_the_audio_lock` |
| 157 | High | Cut with notes selected can delete the whole clip | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 158 | High | Dropping a Set file on the window throws away unsaved changes | 2026-12-04 05:42 | 2026-12-07 13:34, `4c07b09` | Test `a_dropped_set_asks_before_it_opens` |
| 166 | High | Locate Missing Samples skips Undo and the save prompt | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 258 | High | Saving erases the stored state of a hosted plug-in that isn't running here | 2026-12-04 07:33 | 2026-12-07 13:34, `4c07b09` | Test `a_plugin_not_running_here_keeps_its_state` |
| 28 | Medium | A clip with a huge length freezes the window | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Test `huge_lengths_are_held_in_reach` |
| 65 | Medium | Deleting or inserting a scene while clips play switches tracks to other clips | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 69 | Medium | Capture Scene's copies share ids with the originals, so edits hit the wrong clip | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 73 | Medium | Typing "nan" as the tempo sets a NaN tempo | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `typed_values_must_be_finite_and_in_range` |
| 74 | Medium | Extract Chain on a return or main track deletes the chain | 2026-12-04 07:33 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 75 | Medium | The browser reads folders from disk every frame in Current Project and User Library |  | 2026-12-07 21:40, `eece927` | Test `folder_lists_and_dates_are_read_once` |
| 79 | Medium | A rack's Auto Select fills the undo history while you play | 2026-12-05 18:47 | 2026-12-07 13:34, `4c07b09` | Test `auto_select_adds_no_undo_step` |
| 159 | Medium | Cut on a group track loses the tracks inside it | 2026-12-05 19:27 | 2026-12-06 01:37, `8365079` | Test `a_group_is_copied_with_its_tracks` |
| 160 | Medium | Unfreezing after scene edits puts clips in the wrong scenes | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 163 | Medium | Hot-swap stays on after another Set is opened | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 164 | Medium | Import Audio with several files keeps only the last |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 169 | Medium | Arpeggiate on a very long note hangs or runs out of memory |  | 2026-12-07 01:41, `b0988b6` | Test `arpeggiate_is_bounded` |
| 172 | Medium | Duplicate Loop ignores the loop start | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Test `duplicate_loop_copies_only_the_loop` |
| 173 | Medium | Collect All and Save collects nothing |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 282 | Medium | An effect dropped onto a frozen track is lost at Unfreeze | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 291 | Medium | Arpeggiate on a clip with many notes freezes the window |  | 2026-12-07 01:41, `b0988b6` | Test `arpeggiate_is_bounded` |
| 292 | Medium | Arpeggiate throws away probability, velocity range and MPE |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log; the test is not named per finding there) |
| 293 | Medium | Duplicate Chain leaves nested devices sharing ids with the original | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `a_copy_points_at_its_own_devices` |
| 317 | Medium | After a scene insert or delete, the engine plays shifted slots against the old Set until the frame ends | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 322 | Medium | Deleting the scene whose clip is playing leaves its notes sounding | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 324 | Medium | Undo and Redo of a scene insert or delete still switch playing tracks to other clips | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 325 | Medium | MIDI and key mappings to a clip slot or scene stay on the old row after a scene insert or delete | 2026-12-04 12:23 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 333 | Medium | A queued stop on an empty slot is not moved when scenes are inserted or deleted | 2026-12-04 15:43 | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out, with #352 (round 90 of the refactor log, which names the round’s tests together) |
| 352 | Medium | A stop queued on an empty slot becomes a clip launch when that scene is deleted |  | 2026-12-05 17:48, `20a6dd8` | Test `engine::a_playing_clip_is_followed_by_its_id` |
| 354 | Medium | Edits made without the mouse reach the engine before they are checked | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 402 | Medium | Cut on a Shift-selected block of clip slots copies one clip but deletes them all |  | 2026-12-07 21:40, `eece927` | Test `cut_and_paste_take_only_what_they_hold` |
| 404 | Medium | Ungroup on a rack can stack several instruments on one track and drops the chain mix and macros | 2026-12-06 13:44 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 417 | Medium | Expand All Folders leaves nested folders closed |  | 2026-12-05 23:43, `2ad3cf7` | Test `expand_all_opens_every_level` |
| 418 | Medium | The metronome's '1 Bar' rhythm keeps the bar length from when it was picked |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_one_bar_click_follows_the_time_signature` |
| 419 | Medium | Files added to a Places folder never appear until AbleCraft restarts | 2026-12-05 21:59 | 2026-12-07 13:34, `4c07b09` | Test `opening_a_section_again_reads_its_folders_afresh` |
| 457 | Medium | Edits from menus, keys, typed fields and mapped controllers get only the quick repairs again |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 33 | Low | Settings > MCP can crash on a hand-edited token | 2026-12-05 22:43 | 2026-12-07 01:41, `b0988b6` | Tests in `mcp_live::token_preview_tests`, checked to fail without the fix |
| 70 | Low | Hot-swap can put an instrument on an audio track, or a second one on a MIDI track |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 71 | Low | Dragging a track header in Session View ignores groups |  | 2026-12-07 21:40, `eece927` | Test `a_dragged_group_moves_whole` |
| 72 | Low | Deleting a device leaves its automation lanes and modulator targets behind |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 78 | Low | The Date Modified column asks the disk for every file's date every frame |  | 2026-12-07 21:40, `eece927` | Test `folder_lists_and_dates_are_read_once` |
| 81 | Low | The Rename dialog can rename the wrong clip or track if the Set changes | 2026-12-06 15:28 | 2026-12-07 13:34, `4c07b09` | Test `rename_closes_when_the_set_changes` |
| 179 | Low | Edit MIDI Map from the menu leaves Key Map on | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 202 | Low | While an assistant waits for a change, the interface takes the engine lock ten times a second |  | 2026-12-07 21:40, `eece927` | Test `live_state_counts_bars_from_zero` |
| 284 | Low | Paste Device puts MIDI effects on audio tracks and anything on frozen tracks |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 285 | Low | Tracks made from a saved default track keep the original's modulator targets |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 286 | Low | Narrow Grid from a 1-bar grid always jumps to 2 beats |  | 2026-12-07 21:40, `eece927` | Test `narrowing_a_bar_grid_goes_finer` |
| 287 | Low | The selected locator index goes stale when locators are added or removed |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 288 | Low | Duplicate on a group track copies only the empty group | 2026-12-05 19:27 | 2026-12-06 01:37, `8365079` | Test `a_group_is_copied_with_its_tracks` |
| 296 | Low | Deleting a chain above the selected one selects a different chain | 2026-12-06 14:23 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 297 | Low | An extreme number in a bar.beat.sixteenth field overflows | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `typed_values_must_be_finite_and_in_range` |
| 328 | Low | A menu action queued in the same frame as a dropped Set hits the new Set | 2026-12-04 12:23 | 2026-12-07 13:34, `4c07b09` | Test `a_dropped_set_asks_before_it_opens` |
| 335 | Low | Edits made without a mouse button held still run the full check every frame | 2026-12-05 16:05 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 337 | Low | The end of a drag can reach the undo history without the full check | 2026-12-04 15:43 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 405 | Low | Dragging an arrangement clip can leave two clips playing over each other on one lane |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log, which names the round’s tests together) |
| 407 | Low | Dragging a playing session clip to the empty area makes a new track and stops the clip |  | 2026-12-07 21:40, `eece927` | Test `a_playing_clip_moved_to_a_new_track_keeps_playing` |
| 409 | Low | Duplicate Time with a time selection moves the loop brace | 2026-12-05 19:27 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 411 | Low | Copy to Arrangement during a count-in places the clip before the song start | 2026-12-05 19:27 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 412 | Low | Copied notes can be pasted into an audio clip, where they stay hidden but are saved |  | 2026-12-07 21:40, `eece927` | Test `cut_and_paste_take_only_what_they_hold` |
| 413 | Low | Snap to Scale adds an undo step and marks the Set unsaved when no note moved | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 422 | Low | Extract Chain can make an audio track with MIDI effects, or a track with two instruments | 2026-12-06 13:44 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 440 | Low | Enter in the Arrangement can launch a Session clip | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 441 | Low | Choosing another Play or Record key in Settings does not free Space or F9 | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 442 | Low | Launch Quantization '1 Bar' (Ctrl+9) keeps the bar length from when it was pressed | 2026-12-05 20:24 | 2026-12-06 01:37, `8365079` | Test `bar_quantization_follows_the_time_signature` |
| 445 | Low | Insert Silence and Paste Time run outside the Arrangement from the menu bar or `app.command` | 2026-12-05 19:27 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 477 | Low | An edit made just after moving a mapped control is merged into the control's undo step |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 529 | High | Drawing the waveform of audio with no frames crashes AbleCraft | 2026-12-09 08:32 | 2026-12-09 18:40 | Test `audio_with_no_frames_draws`, checked to fail with the fix taken out |
| 538 | Medium | Recording, Duplicate, Copy to Arrangement and copy-drags can leave two clips playing over each other on one lane (#405 again) | 2026-12-09 08:54 | 2026-12-09 18:40 | Test `new_clips_take_their_place_on_the_lane`, checked to fail with the fix taken out |
| 541 | Medium | A device's Move Left and Move Right can put an effect before the instrument, and add empty undo steps | 2026-12-09 08:54 | 2026-12-09 18:40 | Test `device_moves_keep_the_chain_in_order`, checked to fail with the fix taken out |
| 543 | Medium | Takes recorded at once on two tracks whose names clean up alike are written to one file, one over the other | 2026-12-09 08:54 | 2026-12-09 18:40 | Test `takes_of_two_tracks_of_one_name_keep_their_own_files`, checked to fail with the fix taken out |
| 544 | Medium | Notes recorded into a playing session clip land in the wrong place when its start marker or loop start isn't 0 | 2026-12-09 08:54 | 2026-12-09 18:40 | Test `a_recorded_note_lands_where_the_clip_plays`, checked to fail with the fix taken out |
| 542 | Low | After inserting, duplicating or deleting a scene, the scenes below show a stray number beside their row number | 2026-12-09 16:40 | 2026-12-09 18:40 | Test `numbered_scenes_follow_their_rows`, checked to fail with the fix taken out |
| 545 | Low | Insert Track with a group selected puts the new track between the group's header and its members | 2026-12-09 16:40 | 2026-12-09 18:40 | Test `a_new_track_never_splits_a_group`, checked to fail with the fix taken out |
| 546 | Low | Deleting an arrangement clip leaves the multi-clip selection naming other clips | 2026-12-09 16:40 | 2026-12-09 18:40 | Test `the_picked_clips_stay_the_same_clips`, checked to fail with the fix taken out |
| 294 | Low | The test tone's audio is freed on the audio thread | 2026-12-08 01:46 | 2026-12-11 | Test `the_test_tone_is_not_freed_by_the_engine`, checked to fail with `test_tone_keep` taken out |
| 420 | Low | Options > Edit Key Map opens Settings every time, even when turning Key Map off | 2026-12-05 18:47 | 2026-12-11 | Test `map_modes_toggle_one_at_a_time`, checked to fail with Settings opened again by the toggle (the menu item calls the same `toggle_map_mode`) |
| 414 | Low | With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo | 2026-12-07 17:16 | 2026-12-11 | Test `tap_to_start_waits_for_a_tempo` (new), checked to fail with the fix taken out |
| 547 | Low | After Narrow or Widen Grid, the status line names the wrong grid | 2026-12-09 16:40 | 2026-12-11 | Test `narrow_grid_names_the_grid_it_lands_on` (new), checked to fail with the fix taken out (named by `grid_name`) |
| 331 | Medium | Edit > Delete with notes selected deletes the whole clip again | 2026-12-04 15:43 | 2026-12-11 09:00 | A try-out (2026-12-11): a clip with two notes, one selected, Edit > Delete chosen from the menu bar - the selected note went, the clip and its other note stayed |
| 540 | Medium | A clip dragged onto another track and then sideways moves the wrong automation (#161's fix doesn't cover it) | 2026-12-09 08:54 | 2026-12-11 09:10 | Test `a_clip_dragged_to_another_track_leaves_its_automation_alone` (new: pointer events through the real Arrangement view - the clip dragged onto another track and sideways), checked to fail with the fix taken out |
| 161 | Medium | Moving an arrangement clip sweeps up automation it passes over | 2026-12-07 17:16 | 2026-12-11 09:10 | Test `a_dragged_clip_carries_only_its_own_automation`, checked to fail with the fix taken out (2026-12-11); its other half by #540's test |
| 406 | Low | A clip drag moves whichever clip now sits at the dragged clip's old index | 2026-12-06 15:28 | 2026-12-11 09:25 | Test `a_drag_ends_when_its_clip_is_gone` (new: pointer events through the real Arrangement view, the dragged clip removed mid-drag), checked to fail with the fix taken out |
| 410 | Low | A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note | 2026-12-07 17:16 | 2026-12-11 09:25 | Test `a_copy_drag_back_to_its_start_leaves_no_copies` (new: a Ctrl+drag through the real piano roll, out and back), checked to fail with the fix taken out |
| 443 | Low | A quick drag on an MPE point can add a new point instead of moving it | 2026-12-07 17:16 | 2026-12-11 10:05 | Test `a_quick_flick_moves_the_point_it_began_on` (new: pointer events through the real MPE editor, the pointer far off one frame after the press), checked to fail with the fix taken out |
| 499 | Low | An MPE point drag can move a point on another note when the picked note changes mid-drag | 2026-12-09 14:20 | 2026-12-11 10:05 | Test `a_drag_stops_when_another_note_is_picked` (new: pointer events through the real MPE editor, the other note picked mid-drag), checked to fail with the fix taken out |
| 295 | Low | Dragging the time signature denominator from 32 or 64 jumps elsewhere | 2026-12-07 16:33 | 2026-12-11 11:20 | A try-out (2026-12-11): dragging the denominator in the control bar went 4→32→64 and 64→8→1, and in the Clip panel 4→8→64 and 64→8→1; 32 and 64 were never taken for 4 |
| 283 | Medium | Clicking the beat ruler while playing skips note chasing | 2026-12-05 16:05 | 2026-12-11 11:20 | Test arrange::ruler_click_tests::a_ruler_click_while_playing_chases_the_notes_there clicks the ruler at beat 10 while playing over a long note and hears it at once; setting the beat directly instead of locate fails it |
| 526 | Medium | Dragging a Multi Sampler zone's End to 0 s makes it play the whole sample | 2026-12-09 08:54 | 2026-12-11 11:40 | Test zoneview::zone_field_tests::an_end_dragged_to_zero_keeps_a_short_part drags the End field of a 2 s zone far left and gets a part a frame long, not the whole sample; the old End handler fails it |
| 527 | Low | A zone's Start and End fields can cross, leaving a zone that plays one frame | 2026-12-09 15:30 | 2026-12-11 11:40 | Test zoneview::zone_field_tests::start_and_end_never_cross drags Start far past End and End far before Start and they never cross; the old ranges fail it |
| 156 | High | Dragging the loop brace's start handle can crash AbleCraft | 2026-12-04 05:42 | 2026-12-11 12:30 | Test arrange::menu_delete_tests::a_loop_shorter_than_the_grid_keeps_its_start_handle_safe drags the start handle of a 1-bar loop under a 2-bar grid through the real view; the old clamp panics |
| 277 | High | Delete or Cut from an arrangement clip's menu crashes AbleCraft | 2026-12-04 07:33 | 2026-12-11 12:30 | Test arrange::menu_delete_tests::deleting_the_first_of_three_clips_from_its_menu right-clicks the first of three clips and picks Delete; indexing the clip list as before panics |
| 278 | High | Deleting or ungrouping a track from Session View's name plate crashes AbleCraft | 2026-12-04 07:33 | 2026-12-11 12:30 | Tests session::menu_delete_tests::deleting_the_second_of_four_tracks_from_its_name_plate and grouping_and_ungrouping_from_the_name_plates use the name plate menus' Delete, Group Tracks and Ungroup Tracks; deleting or ungrouping at once (not after the frame) panics |
| 279 | High | Deleting a scene from its menu crashes AbleCraft when a row below is visible | 2026-12-04 07:33 | 2026-12-11 12:30 | Test session::menu_delete_tests::deleting_the_third_of_eight_scenes_from_its_menu deletes scene 3 of 8 from its menu; deleting at once (not after the frame) panics |
| 280 | High | Deleting a locator or time signature change from its menu crashes AbleCraft | 2026-12-04 07:33 | 2026-12-11 12:30 | Test arrange::menu_delete_tests::deleting_the_first_of_three_locators_and_a_time_signature_change uses both menus; indexing the locators or the time signature changes as before panics |
| 259 | High | Dragging a clip envelope's last point can crash AbleCraft | 2026-12-04 07:33 | 2026-12-11 13:10 | Test detail::envelope_drag_tests::the_last_point_past_a_shortened_end_drags_safely grabs a clip envelope's last point with its neighbour past the shortened end in the real Clip view; the old clamp panics |
| 260 | High | Dragging an automation point crashes on a Set with points out of order or NaN | 2026-12-04 07:33 | 2026-12-11 13:10 | Test app_tests::automation_out_of_order_is_put_in_order_on_opening opens a Set with points at 8, 4, 12 and gets them in order, and drops NaN/infinite points; removing the sort or the check fails it (with points in order the drag's own max/min guard can't be reached, so it is not tested on its own) |
| 261 | Medium | Edit > Delete from the menu deletes the whole clip while notes are selected | 2026-12-04 15:43 | 2026-12-11 14:20 | Test app_tests::edit_delete_from_the_menu_bar_deletes_what_was_picked_last draws the whole window and uses the menu bar's Edit > Delete while working in the note editor: the selected note goes, the clip stays; with neither Delete path taking the notes first it fails |
| 318 | Medium | Edit > Delete deletes leftover selected notes instead of the track or clip just picked | 2026-12-04 15:43 | 2026-12-11 14:20 | The same test: a note picked in one clip, another clip clicked, then Edit > Delete from the menu bar deletes that clip; with a pick left over and the note editor not in use, the menu still takes the clip; without the focus check it deletes a note instead |
| 171 | Medium | Stretch ×2 or /2 leaves the loop and markers behind | 2026-12-07 01:41 | 2026-12-11 13:34 | Test `app::app_tests::stretching_a_clip_takes_its_loop_and_markers_along` (presses ×2 and /2 in the clip panel), checked to fail with the fix taken out (the loop and markers stayed at 4, 2 and 8) |
| 165 | Low | Automation points snap to the grid with Snap off | 2026-12-07 17:16 | 2026-12-11 13:34 | Test `arrange::menu_delete_tests::automation_points_snap_only_with_snap_on` (double-clicks the lane at beat 1.4), checked to fail with the fix taken out (the point snapped to beat 1) |
| 162 | Medium | A clip dropped or pasted onto a group or frozen track disappears | 2026-12-05 17:28 | 2026-12-11 13:34 | Paste: test `scene_mappings_follow_and_clips_stay_off_groups`. Session drop: test `a_session_clip_is_not_dropped_onto_a_group_or_frozen_track`. Arrangement drag: test `arrange::clip_drag_view_tests::a_clip_is_not_dragged_onto_a_group_or_frozen_lane`. Each checked to fail with its check taken out (the group and frozen halves of the lane drag on their own too) |
| 170 | Medium | Rack macro mappings move to the wrong chain or device | 2026-12-07 01:41 | 2026-12-11 14:06 | Tests `duplicating_a_chain_keeps_the_macros_on_their_chains` (Duplicate Chain from the chain's menu) and `devices_dropped_into_a_chain` (a MIDI Chord dragged in front of the mapped instrument), each checked to fail with its macro fix-up taken out; the Add Device menu makes the same call |
| 539 | Low | After New or Open, tracks can show the old Set's lane heights and automation lanes | 2026-12-09 16:40 | 2026-12-11 14:06 | Test `a_new_set_forgets_the_old_sets_lane_views`, checked to fail with the clears taken out of `replace_song` |
| 415 | Medium | View > Zoom In makes the interface smaller on a display scaled above 100 % | 2026-12-07 17:16 | 2026-12-11 14:06 | Test `zoom_in_grows_the_interface_on_a_scaled_display` (native scaling 150 %, View > Zoom In through `run_command`), checked to fail with the step taken from the window's zoom factor again |
| 423 | Low | Dragging a rack from the browser into a chain nests a rack inside a rack | 2026-12-06 13:44 | 2026-12-11 14:06 | Test `devices_dropped_into_a_chain`: a Rack dragged from the browser into a chain is refused; checked to fail with the refusal taken out (the rack went in) |
| 548 | Low | With the computer MIDI keyboard on a non-QWERTY layout, some key mappings never fire and some note keys stop playing | 2026-12-09 16:40 | 2026-12-11 14:15 | Test `key_mappings_skip_note_keys_by_where_they_sit` (AZERTY: Q typed from the A position): a mapping on Q doesn't fire and neither the metronome nor the draw key toggles, a free key works; checked to fail with the mapping check, then the metronome/draw check, going by the typed letter again |
| 534 | Low | The browser's Back and Forward keep Show Similar Files and the old folder lists | 2026-12-09 16:40 | 2026-12-11 14:15 | Test `going_back_in_the_browser_ends_show_similar`, checked to fail with the clear taken out of `browser_back` |
| 509 | Low | A second, different file dialog asked for in the same frame is silently dropped | 2026-12-09 14:20 | 2026-12-11 14:22 | Test `filedlg::same_frame_tests::different_dialogs_in_one_frame_are_both_asked`, checked to fail with the old one-per-frame guard (1 dialog queued, not 3) |

## Files (63)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 34 | High | Opening a Set or preset with bad loop values crashes AbleCraft | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_set_opens_without_a_crash` |
| 36 | High | On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `network_paths_from_files_are_refused` |
| 113 | High | A Live Set with a grouped return track crashes AbleCraft | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_set_opens_without_a_crash` |
| 219 | High | On Windows, `\??\` paths still let a Set reach another computer | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `network_paths_from_files_are_refused` |
| 226 | High | A Set whose samples are on another network share reopens silent, and saving keeps it that way | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `network_paths_from_files_are_refused` |
| 262 | High | Locate Missing Samples still reaches network computers a Set names | 2026-12-04 07:33 | 2026-12-09 18:15 | Test `model::own_folder_tests::a_network_folder_is_never_looked_in` (new; the folder choice moved into `own_folder` for it, same behaviour), checked to fail with the sample's own folder always trusted |
| 437 | High | A Set file can give a note a pitch above 127, which can crash the audio thread |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 3 | Medium | A compressed Set or preset can unpack to any size (gzip bomb) | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `a_compressed_file_is_unpacked_only_up_to_the_limit` |
| 35 | Medium | A Set can load with a NaN tempo, volume or setting | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 37 | Medium | A small Set can use up all memory through its track and scene counts | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 38 | Medium | A small SFZ can hang AbleCraft or use up its memory | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_hostile_sfz_is_bounded` |
| 39 | Medium | A Set with many missing samples can freeze AbleCraft while it opens |  | 2026-12-07 21:40, `eece927` | Test `missing_samples_are_found_from_one_walk` |
| 40 | Medium | Load IR on a return or main track always fails |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 41 | Medium | Loading a second SoundFont can replace the samples a saved Set uses |  | 2026-12-07 21:40, `eece927` | Test `fonts_of_one_name_keep_their_own_samples` |
| 114 | Medium | A Set can load notes with a NaN or huge start or length | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 115 | Medium | A Set's audio clip can play at infinite or NaN gain or pitch | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 116 | Medium | An SFZ with a "nan" value loads a zone that outputs NaN | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_sfz_is_bounded` |
| 117 | Medium | A Scala tuning file can set NaN or infinite pitches | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `a_tuning_with_pitches_out_of_range_is_refused` |
| 118 | Medium | Convert to MIDI puts notes at the wrong times on looped or warped clips | 2026-12-08 14:07 | 2026-12-09 18:15 | Tests `app::app_tests::converted_hits_follow_the_clips_warping` (a warped clip) and the new `a_looped_clip_converts_at_its_own_beats` (a looped arrangement clip), each checked to fail with the old straight line from the first frame to the last |
| 119 | Medium | A large SFZ can freeze AbleCraft while it is read | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_sfz_is_bounded` |
| 218 | Medium | A single SFZ define can still use up all memory before the size check runs | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `a_hostile_sfz_is_bounded` |
| 232 | Medium | Opening a Set decodes the same sample again for every clip that uses it |  | 2026-12-07 21:40, `eece927` | Test `a_file_in_use_is_decoded_once` |
| 236 | Medium | Convert to New MIDI Track can put two instruments on one track | 2026-12-07 01:41 | 2026-12-09 18:15 | Test `app::app_tests::convert_puts_one_instrument_on_a_default_track` (new: a default MIDI track with an instrument and an effect), checked to fail with the instrument pushed after the default's devices |
| 237 | Medium | Dragging a SoundFont or SFZ over an audio track reads the whole file on the UI thread |  | 2026-12-07 21:40, `eece927` | Test `only_presets_are_read_for_their_kind` |
| 347 | Medium | Huge warp marker times in a Live Set can put NaN into the mix | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `early_notes_main_automation_and_warp_markers` |
| 348 | Medium | Notes before a MIDI clip's beat 0 are lost when a Live Set is opened | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `early_notes_main_automation_and_warp_markers` |
| 349 | Medium | The Main track's automation is not imported from a Live Set | 2026-12-04 15:43 | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 356 | Medium | Tempo automation from a Live Set is still dropped |  | 2026-12-05 17:48, `20a6dd8` | Test `als::early_notes_main_automation_and_warp_markers` |
| 371 | Medium | Samples from a rack preset without usable drum branches land on MIDI notes 0, 1, 2… |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 110 of the refactor log, which names the round’s tests together) |
| 372 | Medium | A Multi Sampler zone in a Set or preset can play at infinite gain |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 373 | Medium | Loading a SoundFont decodes the same sample again for every region that uses it |  | 2026-12-07 21:40, `eece927` | Test `a_file_in_use_is_decoded_once` |
| 374 | Medium | A `//` comment containing `/*` swallows the rest of an SFZ file |  | 2026-12-07 01:41, `b0988b6` | Test `comments_and_loop_points_are_read` |
| 375 | Medium | SFZ loop points and sample offsets are ignored |  | 2026-12-07 01:41, `b0988b6` | Test `comments_and_loop_points_are_read` |
| 378 | Medium | Presets, kits, grooves and tunings that are not gzip-compressed are read with no size limit |  | 2026-12-07 01:41, `b0988b6` | Test `text_past_the_limit_is_refused` |
| 400 | Medium | Freezing a track again overwrites the render that undo steps and duplicates still point to | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | Test `each_freeze_writes_its_own_render` |
| 501 | Medium | Separate Stems can still run out of memory on a recording that passes the 10-minute check (#43 again) | 2026-12-09 11:14 | 2026-12-09 18:40 | Test `blocks_give_the_same_stems_as_the_whole`, checked to fail with the fix taken out |
| 503 | Medium | SFZ release-trigger regions, round-robins and random layers all play at once on every note | 2026-12-09 11:35 | 2026-12-09 18:40 | Test `only_the_first_layer_of_a_key_is_kept`, checked to fail with the fix taken out |
| 504 | Medium | Convert Melody to MIDI hangs and fills memory on audio below 100 Hz sample rate | 2026-12-09 11:14 | 2026-12-09 18:15 | Test `convert::low_rate_tests::a_very_low_rate_ends` runs the case that hung (50 Hz and 1 Hz) and ends; not run without the fix, which loops for good and fills the memory |
| 505 | Medium | Sets handed to the running AbleCraft can be lost while the new launch says they were handed over (#458 again) | 2026-12-09 11:14 | 2026-12-09 18:40 | Test `a_hand_over_not_taken_stays_with_the_launch`, checked to fail with the fix taken out |
| 507 | Medium | Opening a huge `.sfz` reads the whole file into memory, twice, with no size limit | 2026-12-09 11:14 | 2026-12-09 18:40 | Test `a_huge_sfz_is_refused_before_it_is_read`, checked to fail with the fix taken out |
| 42 | Low | A hostile SoundFont can fill the disk |  | 2026-12-07 01:41, `b0988b6` | Test `a_font_writes_only_so_much` |
| 43 | Low | Separate Stems on a long file can run out of memory |  | 2026-12-07 01:41, `b0988b6` | Test `long_recordings_are_refused_by_stems_and_convert` |
| 120 | Low | Convert to MIDI freezes the window on a long clip |  | 2026-12-07 01:41, `b0988b6` | Test `long_recordings_are_refused_by_stems_and_convert` |
| 121 | Low | A SoundFont sample below 8 kHz plays too high and too fast | 2026-12-08 01:46 | 2026-12-09 18:15 | With #479: test `codec_tests::a_low_rate_file_keeps_its_rate` (a 4 kHz file opens at 4 kHz), checked to fail with rates raised to 8 kHz; the SoundFont writer keeps the stretch's own rate (`sf2::tests::two_rates_of_one_stretch_are_two_files`, #239) |
| 122 | Low | A groove file's values are not checked | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `a_groove_file_out_of_range_is_refused` |
| 123 | Low | A Set's song positions are not limited | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 124 | Low | A huge GlobalQuantisation crashes debug builds | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 230 | Low | A Set past 512 MB unpacked can report bad text instead of "too big" |  | 2026-12-07 01:41, `b0988b6` | Test `a_cut_inside_a_character_is_still_too_big` |
| 231 | Low | The SFZ cap of 1,024 settings per header lets about 2,047 through | 2026-12-07 01:41 | 2026-12-09 18:15 | Test `sfz::tests::a_header_takes_at_most_1024_settings` (new), checked to fail with the whole body taken while under 1,024 |
| 238 | Low | A huge octave in an SFZ note name overflows |  | 2026-12-05 17:48, `20a6dd8` | Test `model::bad_values_from_a_file_are_repaired` |
| 239 | Low | Two SoundFont samples differing only in rate are written to the same file |  | 2026-12-07 01:41, `b0988b6` | Test `two_rates_of_one_stretch_are_two_files` |
| 240 | Low | Automation point times from a Live Set are not limited | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 241 | Low | A key written with a capital M for major is read as minor |  | 2026-12-07 01:41, `b0988b6` | Test `library::keys_and_genres_from_names` |
| 326 | Low | The count of samples on another computer can be wrong | 2026-12-08 02:33 | 2026-12-09 18:15 | Test `app::app_tests::only_the_sets_own_refusals_are_counted`, checked to fail with every refusal counted |
| 341 | Low | The count of samples on another computer stops at 64 | 2026-12-04 15:43 | 2026-12-07 01:41, `b0988b6` | Test `samples_on_another_computer_are_counted_right` |
| 377 | Low | An SFZ root key pushed outside 0–127 by `transpose` plays at the wrong pitch |  | 2026-12-07 01:41, `b0988b6` | Test `sfz::a_root_pushed_past_the_keys_keeps_its_pitch` |
| 379 | Low | Export MIDI Clip ignores the clip's start marker and loop |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log; the test is not named per finding there) |
| 408 | Low | Opening a huge `.ablecraft` file can use up all memory | 2026-12-07 01:41 | 2026-12-09 18:15 | Test `app::app_tests::a_set_past_the_limit_is_refused` (new; the read moved into `load_set_from` for it, `load_set` passes the 1 GB limit), checked to fail with the Set read with no limit |
| 465 | Low | Sets saved with the old '1 Bar' launch quantization keep a fixed beat grid |  | 2026-12-07 01:41, `b0988b6` | Test `an_old_one_bar_launch_quantization_is_read_as_one_bar` |
| 475 | Low | Every Freeze and Bounce writes new render files that are never deleted |  | 2026-12-07 21:40, `eece927` | Test `unused_renders_are_deleted` |
| 479 | Low | Every sample file below 8 kHz is still read as 8 kHz, so it plays too high and too fast (#121 again) | 2026-12-08 01:46 | 2026-12-09 18:15 | Test `codec_tests::a_low_rate_file_keeps_its_rate`, checked to fail with rates below 8 kHz raised to it |
| 502 | Low | An empty or damaged `instance.key` breaks single-instance for good | 2026-12-09 13:10 | 2026-12-09 18:40 | Test `a_damaged_key_is_replaced_and_kept`, checked to fail with the fix taken out |
| 508 | Low | Two SoundFonts of one name can share a sample folder when their 32-bit hashes collide | 2026-12-09 14:20 | 2026-12-09 18:40 | Test `a_folder_shared_by_two_fonts_keeps_both_sounds`, checked to fail with the fix taken out |

## Instruments and effects (69)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 44 | High | Automating the Convolution Reverb rebuilds it on the audio thread every block | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_control_moved_while_playing_builds_off_the_audio_thread` |
| 46 | Medium | Pitch Correct does nothing at 96 kHz and above |  | 2026-12-07 21:40, `eece927` | Test `pitch_correct_works_at_96_khz` |
| 47 | Medium | One NaN sample stays in the effects' feedback loops for good |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 48 | Medium | Resonators, Three-Band Dynamics and the Vocoder allocate on the audio thread |  | 2026-12-07 21:40, `eece927` | Test `effects_play_without_asking_for_memory` |
| 52 | Medium | A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it |  | 2026-12-07 21:40, `eece927` | Test `a_long_synced_echo_comes_on_time` |
| 53 | Medium | Clip transforms crash on a selection that points past the last note | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | Test `tools_get_only_notes_the_clip_has` |
| 127 | Medium | Pitch Correct's dry and wet sound arrive 15 ms apart |  | 2026-12-07 21:40, `eece927` | Test `pitch_correct_dry_meets_wet` |
| 128 | Medium | The Saturating Limiter's lookahead doesn't stop peaks |  | 2026-12-07 21:40, `eece927` | Test `a_peak_seen_ahead_is_held_down` |
| 129 | Medium | Multi Drive's Rectify shape outputs DC on silence |  | 2026-12-07 21:40, `eece927` | Test `drives_leave_no_offset` |
| 130 | Medium | The granular Random LFO ignores its rate |  | 2026-12-07 21:40, `eece927` | Test `the_lfo_follows_key_and_rate` |
| 131 | Medium | With the pedal down, a key struck again is cut off at pedal-up |  | 2026-12-07 01:41, `b0988b6` | Test `controller_messages_act_on_the_built_in_synths` |
| 132 | Medium | The sustain pedal does nothing on the granular instruments and Cycle Blend |  | 2026-12-07 01:41, `b0988b6` | Test `granular_takes_the_pedal_and_the_panic_messages` |
| 133 | Medium | Long synced times in Granular Delay and Triple Filter Delay are cut short |  | 2026-12-07 21:40, `eece927` | Test `long_delays_fit_their_lines` |
| 134 | Medium | The Generate tools freeze or run out of memory on a very long clip |  | 2026-12-07 01:41, `b0988b6` | Test `generators_stop_at_their_limits` |
| 135 | Medium | The Snare Synth's second partial clicks every cycle |  | 2026-12-07 21:40, `eece927` | Test `the_snare_tone_has_no_click_each_cycle` |
| 136 | Medium | After one correction, Pitch Correct comb-filters the sound |  | 2026-12-07 21:40, `eece927` | Test `pitch_correct_settles_to_one_head` |
| 138 | Medium | The granular instruments and Cycle Blend ignore the Set's tuning | 2026-12-05 20:15 | 2026-12-07 01:41, `b0988b6` | Tests `grain::granular_follows_the_tuning` and `cycleblend::the_note_follows_the_tuning`, checked to fail without the fix |
| 141 | Medium | The Hi-Hat and Cymbal Synths move two octaves per octave | 2026-12-05 20:15 | 2026-12-07 01:41, `b0988b6` | Test `metal_partials_follow_the_key_once` |
| 222 | Medium | The Convolution Reverb starts its builder thread on the audio thread | 2026-12-04 07:33 | 2026-12-07 13:12, `eb0e180` | Test `convo::a_control_moved_while_playing_builds_off_the_audio_thread` |
| 223 | Medium | Old reverb partitions can still be freed on the audio thread | 2026-12-04 15:43 | 2026-12-07 13:12, `eb0e180` | Test `convo::old_partitions_are_never_freed_on_the_audio_thread` (completed by #334), checked to fail without its fix |
| 224 | Medium | The reverb can keep the previous IR file's sound after a new file is loaded | 2026-12-04 07:33 | 2026-12-07 13:12, `eb0e180` | Test `a_late_response_for_the_old_file_is_thrown_away` |
| 233 | Medium | Multi Sampler: with the pedal down, a key struck again is cut off at pedal-up |  | 2026-12-07 01:41, `b0988b6` | Test `notes_live_through_pedals_zone_changes_and_loops` |
| 234 | Medium | Any zone change stops every note the Multi Sampler is playing, with a click |  | 2026-12-07 01:41, `b0988b6` | Test `notes_live_through_pedals_zone_changes_and_loops` |
| 235 | Medium | The Multi Sampler and One-Shot Sampler allocate on the audio thread |  | 2026-12-07 21:40, `eece927` | Test `samplers_queue_notes_without_asking_for_memory` |
| 245 | Medium | Pitch Correct allocates on the audio thread about 47 times a second |  | 2026-12-07 21:40, `eece927` | Test `effects_play_without_asking_for_memory` |
| 246 | Medium | Spectral Delay, Blur and Resonator mix the dry sound one sample early |  | 2026-12-07 21:40, `eece927` | Test `spectral_dry_sound_is_in_time` |
| 247 | Medium | Looper Overdub at Half or Double speed damages the loop |  | 2026-12-07 21:40, `eece927` | Test `overdub_writes_each_sample_once` |
| 334 | Medium | Old reverb partitions can be freed on the audio thread again when the waiting slots are full | 2026-12-04 15:43 | 2026-12-07 13:12, `eb0e180` | Test `old_partitions_are_never_freed_on_the_audio_thread` |
| 370 | Medium | A looped Multi Sampler or SoundFont note stops dead at the loop end on key-up instead of releasing |  | 2026-12-07 01:41, `b0988b6` | Test `notes_live_through_pedals_zone_changes_and_loops` |
| 393 | Medium | In Grain Stream, LFO Key does nothing unless LFO Restart is on |  | 2026-12-07 21:40, `eece927` | Test `the_lfo_follows_key_and_rate` |
| 396 | Medium | All Sound Off only releases the built-in synths, and Reset All Controllers is ignored |  | 2026-12-07 01:41, `b0988b6` | Test `controller_messages_act_on_the_built_in_synths` |
| 461 | Medium | The Set check limits a zone's tune to ±100 cents, so some SoundFont zones play out of tune |  | 2026-12-07 01:41, `b0988b6` | Test `the_set_check_keeps_imported_zone_tune_and_gain` |
| 50 | Low | With the sustain pedal down, the Duo Synth's held-note list grows without limit |  | 2026-12-07 01:41, `b0988b6` | Test `controller_messages_act_on_the_built_in_synths` |
| 51 | Low | Automating a drum kit macro allocates a string per mapping |  | 2026-12-07 21:40, `eece927` | Test `a_kit_macro_moves_without_asking_for_memory` |
| 137 | Low | Vinyl, Tube Drive and Pedal add a DC offset |  | 2026-12-07 21:40, `eece927` | Test `drives_leave_no_offset` |
| 139 | Low | Spectral Delay's longest time shrinks at high sample rates |  | 2026-12-07 21:40, `eece927` | Test `lines_hold_their_longest_times` |
| 142 | Low | String Physics plays low notes sharp at high sample rates | 2026-12-05 20:15 | 2026-12-07 01:41, `b0988b6` | Test `a_low_string_is_in_tune_at_a_high_rate` |
| 143 | Low | Cycle Blend's Blend mode is silent with only sample B |  | 2026-12-07 21:40, `eece927` | Test `blend_with_only_sample_b_plays` |
| 144 | Low | Dual Reverb's last reflections clamp at maximum Predelay and Size |  | 2026-12-07 21:40, `eece927` | Test `lines_hold_their_longest_times` |
| 242 | Low | Stop cuts the One-Shot Sampler's hits with a click |  | 2026-12-07 01:41, `b0988b6` | Test `stop_fades_a_hit_out` |
| 248 | Low | String Physics ignores pitch bend and vibrato on notes already sounding |  | 2026-12-07 01:41, `b0988b6` | Test `controller_messages_act_on_the_built_in_synths` |
| 249 | Low | Cycle Blend ignores pitch bend, the mod wheel and All Notes Off |  | 2026-12-07 01:41, `b0988b6` | Test `cycle_blend_takes_bend_pedal_and_panic` |
| 250 | Low | The Connect transform can freeze the window on two notes far apart |  | 2026-12-07 01:41, `b0988b6` | Test `generators_stop_at_their_limits` |
| 251 | Low | The granular instruments ignore All Notes Off and All Sound Off |  | 2026-12-07 01:41, `b0988b6` | Test `granular_takes_the_pedal_and_the_panic_messages` |
| 252 | Low | Granular Delay reads past its 4-second buffer at high pitch and low Frequency |  | 2026-12-07 21:40, `eece927` | Test `long_delays_fit_their_lines` |
| 254 | Low | Stacks' Chord Every shows a quarter of the real value |  | 2026-12-07 21:40, `eece927` | Test `the_tools_say_what_they_did` |
| 255 | Low | Euclidean's status line reports Hits as set, not as used |  | 2026-12-07 21:40, `eece927` | Test `the_tools_say_what_they_did` |
| 256 | Low | Chop's status line counts the notes it skipped |  | 2026-12-07 21:40, `eece927` | Test `the_tools_say_what_they_did` |
| 257 | Low | In benchmark mode the Frequency Shifter shifts by twice the amount |  | 2026-12-07 21:40, `eece927` | Test `the_benchmark_way_shifts_the_same` |
| 321 | Low | The Convolution Reverb can allocate on the audio thread when its builder queue is full | 2026-12-04 15:43 | 2026-12-07 13:12, `eb0e180` | Test `convo::old_partitions_are_never_freed_on_the_audio_thread` (completed by #334), checked to fail without its fix |
| 376 | Low | The Multi Sampler applies the sustain pedal and All Notes Off ahead of earlier notes in the same block |  | 2026-12-07 01:41, `b0988b6` | Test `notes_live_through_pedals_zone_changes_and_loops` |
| 392 | Low | The Auto Filter allocates on the audio thread the first time it gets a sidechain key |  | 2026-12-07 21:40, `eece927` | Test `effects_play_without_asking_for_memory` |
| 395 | Low | In a non-equal tuning, bending a note past half a semitone makes its pitch jump |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_bend_glides_between_tuned_keys` |
| 476 | Low | The Set check raises very quiet sample zones to -70 dB |  | 2026-12-07 01:41, `b0988b6` | Test `the_set_check_keeps_imported_zone_tune_and_gain` |
| 511 | Medium | Grain Studio plays out of tune in a non-equal tuning, by several semitones with Glide up (#138 again) | 2026-12-09 11:14 | 2026-12-09 18:40 | Test `studio_glide_keeps_the_tuning`, checked to fail with the fix taken out |
| 512 | Medium | Duo Synth: with the pedal down, a key struck again is cut off at pedal-up (#131 again) | 2026-12-09 11:14 | 2026-12-09 18:40 | Test `a_key_struck_again_under_the_pedal_stays`, checked to fail with the fix taken out |
| 517 | Low | The Saturating Limiter reports less latency than it adds when 3 ms isn't a whole number of samples | 2026-12-09 13:10 | 2026-12-09 18:40 | Test `the_delay_is_the_latency_reported_at_44_1`, checked to fail with the fix taken out |
| 513 | Low | The six drum synths ignore All Sound Off and All Notes Off (#396 again) | 2026-12-09 15:30 | 2026-12-09 18:40 | Test `drum_synths_obey_the_all_offs`, checked to fail with the fix taken out |
| 45 | Medium | Grain Studio allocates hundreds of strings on the audio thread every block | 2026-12-08 00:13 | 2026-12-11 | Test `held_chords_play_without_asking_for_memory`, checked to fail with Grain Studio's modulation amounts looked up by a built name again |
| 140 | Low | Grain Stream and Studio can allocate on the audio thread while a key is held | 2026-12-08 00:13 | 2026-12-11 | Test `held_chords_play_without_asking_for_memory`, checked to fail with `nexpr` made without room |
| 391 | Medium | A drum kit with many macro mappings does quadratic work on every engine sync | 2026-12-08 00:13 | 2026-12-11 | Test `many_mappings_apply_once_and_are_capped`, checked to fail with the cap taken out and, separately, with the macros applied on every push |
| 397 | Low | A burst of notes on a Plucked Duo Synth can overload one audio block | 2026-12-08 00:13 | 2026-12-11 | Test `a_pluck_fills_the_string_as_it_is_read` (new), checked to fail with the fix taken out (the whole string filled at the pluck) |
| 510 | Low | A Multi Sampler voice can keep playing a replaced sample at the old position and pitch | 2026-12-09 14:20 | 2026-12-11 | Test `a_replaced_sample_stops_its_notes` (new), checked to fail with either half of the fix taken out (the zones before kept with their samples; the voice stopped when its sample is set) |
| 514 | Low | Cycle Blend and the granular instruments start notes queued before a Stop, which then hang | 2026-12-09 15:30 | 2026-12-11 | Tests `a_note_queued_before_a_stop_never_starts` (new, Cycle Blend and the three granular instruments), each checked to fail with its fix taken out |
| 515 | Low | A stolen granular voice's grains keep playing at the old pitch with the new note's envelope | 2026-12-09 15:30 | 2026-12-11 | Test `a_stolen_voice_drops_its_old_grains` (new), checked to fail with the fix taken out |
| 516 | Low | Stutter Repeat with Grid 1 Bar cuts its slice short below about 28 BPM | 2026-12-09 15:30 | 2026-12-11 | Test `a_one_bar_slice_fits_at_20_bpm` (new), checked to fail with the fix taken out (an 8.5 s buffer) |
| 390 | Medium | The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates | 2026-12-08 16:38 | 2026-12-11 14:22 | Test `convo::partition_limit_tests::a_long_decay_is_bounded_at_high_rates`, checked to fail with the cap taken out (1501 partitions at 192 kHz) |
| 389 | Low | If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread | 2026-12-08 00:13 | 2026-12-11 14:22 | Test `convo::builder_panic_tests::a_build_that_panics_leaves_the_builder_running` (a response from a sample that panics when read, then an ordinary one), checked to fail without the catch_unwind (the builder thread died and the next build never came) |
| 49 | Medium | Loading a sample into Cycle Blend stalls the audio | 2026-12-08 14:07 | 2026-12-11 14:22 | Test `cycleblend::background_analysis_tests::a_live_source_is_analysed_off_the_engine`, checked to fail with the live path analysing the sample in place again ('not analysed under the engine's lock') |

## Song model and editing (59)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 54 | High | Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `time_edits_move_every_lane` |
| 55 | High | Take lanes and samples inside racks are silent after a Set is reopened | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `reopening_loads_takes_racks_and_frozen_tracks` |
| 146 | High | A frozen track saved, reopened and unfrozen comes back silent | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `reopening_loads_takes_racks_and_frozen_tracks` |
| 56 | Medium | Deleting a return leaves sends, send automation and mappings on the wrong return | 2026-12-04 07:33 | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 57 | Medium | Paste Time puts automation on whichever lane is in the same position | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `time_edits_move_every_lane` |
| 58 | Medium | A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired | 2026-12-04 12:23 | 2026-12-06 01:37, `8365079` | Test `fix_repairs_ids_tempo_signatures_and_deep_racks` |
| 59 | Medium | Changing a warped clip's BPM leaves its warp markers behind |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log, which names the round’s tests together) |
| 61 | Medium | Insert MIDI Clip crashes when the Set has no tracks | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 64 | Medium | A pasted or duplicated track's automation and modulators still point at the original's devices | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `a_copy_points_at_its_own_devices` |
| 147 | Medium | Inserting a track can move another track's routing onto the new track |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 150 | Medium | Dragging an MPE point crashes on a Set with points out of order | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `expression_points_are_tidied` |
| 151 | Medium | A small hostile MIDI file can hang Import MIDI File | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Test `midi_import_is_bounded_and_keeps_its_clips` |
| 152 | Medium | Devices two racks deep in an older Set can crash the device panel | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `fix_repairs_ids_tempo_signatures_and_deep_racks` |
| 263 | Medium | The 3-minute demo's drum fill bars play only four kicks |  | 2026-12-05 23:43, `2ad3cf7` | Test `the_fill_bars_play_the_roll` |
| 264 | Medium | Delete, Cut, Insert and Paste Time bend automation outside the edited range | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 267 | Medium | Delete Time drops the time signature in force after the cut | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 268 | Medium | Cut Time then Paste Time loses the range's time signatures and locators | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 269 | Medium | A Set with time signature changes out of order gets wrong bars | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 270 | Medium | A Set with an id near the maximum crashes debug builds or reuses ids | 2026-12-04 07:33 | 2026-12-06 01:37, `8365079` | Test `a_set_with_ids_out_of_range_is_refused` |
| 271 | Medium | Every loaded sample is kept in memory twice |  | 2026-12-07 21:40, `eece927` | Test `a_sample_is_held_once` |
| 320 | Medium | Paste Time and Duplicate Time can start or leave the pasted piece in the wrong time signature | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `time_edits_keep_edges_signatures_and_locators` |
| 323 | Medium | A copied track's clip envelopes still name the original's devices | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_copy_points_at_its_own_devices` |
| 336 | Medium | A copied frozen track keeps the source track's device ids in its frozen original | 2026-12-04 15:43 | 2026-12-06 01:37, `8365079` | Test `a_copied_frozen_track_gets_ids_of_its_own` |
| 380 | Medium | Clip envelopes on a send drive the wrong return after a return is deleted |  | 2026-12-05 17:48, `20a6dd8` | A test checked to fail with its fix taken out (round 90 of the refactor log, which names the round’s tests together) |
| 381 | Medium | Cut Time then Paste Time loses the take-lane recordings in the range |  | 2026-12-05 23:43, `2ad3cf7` | Test `time_edits_keep_edges_signatures_and_locators` |
| 382 | Medium | Consolidate brings back the notes of deactivated clips |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log; the test is not named per finding there) |
| 383 | Medium | Moving to another track keeps the old track's device number selected | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 401 | Medium | Unfreeze throws away the name, group, routing and automation changed while the track was frozen | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 109 of the refactor log, which names the round’s tests together) |
| 403 | Medium | Notes recorded into the right half of a split arrangement clip land in a part that never plays |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log, which names the round’s tests together) |
| 464 | Medium | A duplicated or pasted group keeps its sidechains on the original tracks |  | 2026-12-07 01:41, `b0988b6` | Test `a_copied_group_keys_from_its_own_tracks` |
| 62 | Low | Consolidate keeps notes that are never heard |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log; the test is not named per finding there) |
| 63 | Low | Grouping tracks from different groups splits another group |  | 2026-12-05 23:43, `2ad3cf7` | Test `grouping_across_groups_keeps_each_group_whole` |
| 149 | Low | In the small demo Set, editing a duplicated clip jumps to its twin |  | 2026-12-05 23:43, `2ad3cf7` | Test `the_demo_clips_have_ids_of_their_own` |
| 154 | Low | Consolidating MIDI clips drops their groove and envelopes |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log; the test is not named per finding there) |
| 228 | Low | `Song::fix` still misses the device ids inside a frozen track's original | 2026-12-04 12:23 | 2026-12-06 01:37, `8365079` | Test `fix_repairs_ids_tempo_signatures_and_deep_racks` |
| 273 | Low | Changing a warped clip's BPM leaves its clip envelopes behind |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 115 of the refactor log, which names the round’s tests together) |
| 274 | Low | The File Manager leaves out most of the samples a Set uses |  | 2026-12-05 23:43, `2ad3cf7` | Test `every_sample_the_set_uses_is_listed` |
| 275 | Low | The solo shortcut does not unsolo return tracks | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 276 | Low | The arm shortcut on a return or Main adds an empty undo step | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 384 | Low | Automation on a device in a drum kit's return chain has no name, start value or effect |  | 2026-12-07 01:41, `b0988b6` | Test `device_ids_and_macro_places_stay_right` |
| 385 | Low | The selection check hashes every note of the selected clip each frame |  | 2026-12-07 21:40, `eece927` | Test `an_idle_frame_checks_nothing_again` |
| 386 | Low | Consolidate Time to New Scene adds an empty scene when there is nothing to consolidate | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 387 | Low | Import MIDI File in Session View loses the clips when the Set has no scenes |  | 2026-12-07 01:41, `b0988b6` | Test `midi_import_is_bounded_and_keeps_its_clips` |
| 388 | Low | With a return or the Main track selected, the next- and previous-track keys jump to the wrong track | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (round 108 of the refactor log, which names the round’s tests together) |
| 478 | Low | Grouping tracks from two sub-groups of one group takes them out of that group |  | 2026-12-07 01:41, `b0988b6` | Test `grouping_from_two_sub_groups_stays_in_their_group` |
| 518 | Medium | Consolidate gives out-of-time audio in a Set with a tempo lane (#153's fix doesn't reach it) | 2026-12-09 11:35 | 2026-12-09 18:40 | Test `consolidate_follows_the_tempo_lane`, checked to fail with the fix taken out |
| 519 | Medium | Consolidating MIDI puts clip envelope points where the clip was never heard (#154 again) | 2026-12-09 11:35 | 2026-12-09 18:40 | Test `consolidated_envelopes_are_where_the_clips_play`, checked to fail with the fix taken out |
| 520 | Medium | Insert, Delete, Cut, Paste and Duplicate Time on a frozen track are undone by Unfreeze | 2026-12-09 11:35 | 2026-12-09 18:40 | Test `time_edits_reach_a_frozen_tracks_original`, checked to fail with the fix taken out |
| 521 | Low | Audio Quantize turns warping on and sets the clip's tempo even when it pins no hits | 2026-12-09 13:10 | 2026-12-09 18:40 | Test `audio_quantize_with_no_hits_leaves_the_clip_alone`, checked to fail with the fix taken out |
| 523 | Low | Slice to New MIDI Track's '1 Bar' uses the Set's base time signature | 2026-12-09 15:30 | 2026-12-09 18:40 | Test `slicing_takes_only_the_audio_played`, checked to fail with the fix taken out |
| 524 | Low | Slice to New MIDI Track doesn't keep the source clip's loop | 2026-12-09 15:30 | 2026-12-09 18:40 | Test `slicing_takes_only_the_audio_played` (its loop cases), checked to fail with the fix taken out |
| 60 | Medium | The tempo follower does heavy work on the audio thread once a second | 2026-12-08 01:46 | 2026-12-11 | Tests `listening_asks_for_no_memory_at_any_rate` and `the_tempo_follows_the_beat_on_the_input`, each checked to fail with its part of the fix taken out (the reused estimate buffers; the follower made in `set_follow`); the `lag_lo` floor is a backstop now that the hop scales with the rate (500 Hz runs fine without it) |
| 266 | Medium | Audio Quantize throws away hand-placed warp markers | 2026-12-08 02:33 | 2026-12-11 | Test `audio_quantize_keeps_hand_placed_markers`, checked to fail with the fix taken out |
| 272 | Low | Slice to New MIDI Track slices audio the clip never plays | 2026-12-08 02:33 | 2026-12-11 | Test `slicing_takes_only_the_audio_played`, checked to fail with either half of the fix taken out (slot clip End, arrangement loop end) |
| 525 | Low | The Tempo Follower can jump on one fresh estimate after a silence | 2026-12-09 15:30 | 2026-12-11 | Tests `silence_forgets_a_waiting_estimate` (new) and `a_jump_needs_two_estimates_that_agree`, each checked to fail with its half of the fix taken out |
| 155 | Low | The Showcase's Info text gets the Fill's follow action backwards | 2026-12-05 21:13 | 2026-12-11 | A text change: reading the code on 2026-12-11 shows the Info text saying the Fill is followed by the clip above it, and `demo.rs` giving it `FollowAction::Previous` |
| 265 | Medium | Slice to New MIDI Track can make a track with two instruments | 2026-12-07 01:41 | 2026-12-11 | Test `slicing_puts_one_instrument_on_a_default_track` (new), checked to fail with the fix taken out (the kit pushed after the default track's synth) |
| 522 | Low | Separate Stems on a deactivated clip makes silent, deactivated stems | 2026-12-09 15:30 | 2026-12-11 | Test `stems_of_a_switched_off_clip_play` (new), checked to fail with the fix taken out |
| 153 | Medium | Consolidated audio drifts out of time when the tempo changes | 2026-12-11 08:40 | 2026-12-11 08:40 | Test `consolidated_warped_audio_stays_warped`, checked to fail with the fix taken out; the tempo-lane half by #518's `consolidate_follows_the_tempo_lane` |

## Tests and startup (41)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 88 | Medium | `--export` can export the demo song instead and still report success |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (round 111 of the refactor log) |
| 300 | Medium | `--export` writes only the loop when the Set was saved with the loop on |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (round 111 of the refactor log) |
| 87 | Low | A second launch drops `--control` and `--arrangement` |  | 2026-12-07 01:41, `b0988b6` | Test `a_second_launch_hands_its_sets_over` |
| 92 | Low | Command-line typos are read as Set names |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (round 111 of the refactor log) |
| 95 | Low | The benchmark sends note-offs on the wrong channel |  | 2026-12-08 20:30 | Not a bug, closed at the person's request: re-checked 2026-12-07, the 0 and 1 in `p.note_off(0, k)` / `p.note_on(1, k, 100)` (`src/bench.rs`) are sample offsets in the block, not MIDI channels - the note is let go, then struck again one sample later; no voices pile up |
| 185 | Low | Command-line options take the next option as their value |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (round 111 of the refactor log) |
| 186 | Low | `--stress` and `--profile` hide write errors and problems |  | 2026-12-07 01:41, `b0988b6` | Test `an_unwritable_report_fails` |
| 187 | Low | With several Sets on the command line, only the last opens |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (round 111 of the refactor log) |
| 188 | Low | An unknown ABLECRAFT_GRAPHICS value quietly means OpenGL |  | 2026-12-07 01:41, `b0988b6` | Test `the_graphics_variable_is_read_in_any_case` |
| 301 | Low | `--export` writes WAV data under any unknown extension |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (round 111 of the refactor log) |
| 453 | Low | The edit fuzz's check passes notes with zero or negative lengths and clips with a NaN offset |  | 2026-12-07 01:41, `b0988b6` | Test `the_check_catches_bad_notes_and_offsets` |
| 455 | Low | The benchmark reports a device it could not create as costing nothing |  | 2026-12-07 01:41, `b0988b6` | Test `a_missing_device_is_not_measured` |
| 456 | Low | The golden comparison measures every difference against the loudest value of both channels |  | 2026-12-07 01:41, `b0988b6` | Test `a_changed_sound_is_caught` |
| 550 | Medium | The edit fuzz can't see a device that crashes during its renders | 2026-12-09 11:35 | 2026-12-09 18:40 | Tests `random_edits_keep_the_set_whole` and `a_panicking_device_never_stops_the_audio` (both read `engine::faults`), checked to fail with the fix taken out |
| 551 | Low | The panic tests can fail at random on the shared panic counter | 2026-12-09 11:35 | 2026-12-09 18:40 | Tests `a_device_failing_on_reset_is_retried_once`, `an_instrument_failing_on_a_note_is_switched_off` and `a_panicking_device_never_stops_the_audio`, counting on their own engine and thread, checked to fail with the fix taken out |
| 555 | Low | Command-line options that don't apply to the chosen mode are ignored without a word | 2026-12-09 17:45 | 2026-12-09 18:40 | Test `options_that_dont_apply_are_refused`, checked to fail with the fix taken out |
| 83 | Medium | The "sounds the same with threads" tests can pass without testing anything | 2026-12-07 23:05 | 2026-12-11 | Test `sharing_tracks_out_sounds_the_same`, checked to fail with the engine's own thread count ignored |
| 180 | Medium | The sound comparisons in tests miss NaN | 2026-12-07 23:05 | 2026-12-11 | Test `golden::nan_is_an_infinite_difference` (new), checked to fail with the NaN check taken out of each of `difference`, `level_change_db`, `codec_tests::worst` and `worst_difference` |
| 483 | Medium | The two new FFT misuse tests fail in CI, which tests the release build | 2026-12-09 08:32 | 2026-12-11 | CI run 48602639352 (`205bd84`): the release-build tests pass, `a_release_build_answers_misuse_safely` included |
| 553 | Low | The rule that puts the Graphics setting back to OpenGL has no test, though it has broken three times | 2026-12-09 17:45 | 2026-12-11 | Test `only_a_failed_directx_start_by_the_setting_resets_it`, checked to fail with the screenshot-run condition taken out of `reset_graphics` |
| 91 | Low | Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data | 2026-12-07 23:05 | 2026-12-11 | Test `golden::only_one_rewrites_the_golden_data` (new: 0, empty and another value check, unset checks), checked to fail with the fix taken out (any value rewriting) |
| 302 | Low | The stacked stress Set is not mixed as its comment says | 2026-12-07 23:05 | 2026-12-11 | Test `stress::tests::every_stacked_copy_is_turned_down_alike` (new), checked to fail with the fix taken out (the first copy left at full level) |
| 303 | Low | `--profile` lists the External Instrument stand-in as a real device | 2026-12-07 23:05 | 2026-12-11 | Test `bench::tests::the_profile_leaves_out_the_external_stand_ins` (new), checked to fail with the fix taken out |
| 447 | Low | The command tests pass for ids that have no handler | 2026-12-07 23:05 | 2026-12-11 | Test `every_ctrl_or_alt_command_runs` fails with the `view.groove_pool` case taken out of `run_command` (an id its own test names); with the fix also taken out it passes, as the finding says |
| 482 | Low | With an unknown ABLECRAFT_GRAPHICS value, a DirectX start that fails no longer puts the setting back | 2026-12-07 23:05 | 2026-12-11 | Test `only_a_failed_directx_start_by_the_setting_resets_it` (the unknown-value case), checked to fail with an unknown ABLECRAFT_GRAPHICS taken as a choice again |
| 556 | Low | The error for two modes at once names only 7 of the 12 modes | 2026-12-09 13:10 | 2026-12-11 | Test `cli_tests::the_two_modes_error_names_every_mode` (new), checked to fail with the fix taken out (a mode left out of the error) |
| 582 | Low | Tests leave folders in the temp folder: one per run, more when a check fails | 2026-12-11 07:22 | 2026-12-11 07:22 | Test `test_dir::tests::a_test_folder_goes_when_its_test_ends` (a passing and a panicking test's folder are both gone); checked to fail with the drop taken out; a full run of the suite (682 passed) leaves no folder or file named by its process in the temp folder |
| 190 | Low | The codec tests leave their files in the temp folder | 2026-12-07 23:05 | 2026-12-11 13:12 | A try-out (2026-12-11): a full run of the test suite (process 14824) left no `ablecraft-codec` folder or file in the temp folder |
| 554 | Low | `play_test_no_note_hangs` passes in its Latch and Echo cases even if no note ever sounds | 2026-12-09 17:45 | 2026-12-11 14:00 | Test `play_test_no_note_hangs`, checked to fail with MIDI Latch, then MIDI Echo, made to let no note through ('the latched note sounds after the key is let go', 'the note sounds through Echo') |
| 93 | Low | The codec and export tests only check the left channel | 2026-12-07 23:05 | 2026-12-11 14:00 | Tests `codec_tests::exports_read_back` and `mp3_export_keeps_length_and_level`, checked to fail with every writer given the left channel on both sides |
| 182 | Medium | The device golden test skips devices missing from the recording | 2026-12-07 23:05 | 2026-12-11 14:00 | Test `every_device_sounds_as_recorded`, checked to fail with `compressor` taken out of tests/golden/devices.json ('compressor: plays but isn't in the recording') |
| 181 | Medium | 68 device golden runs are just the input passed through | 2026-12-07 23:05 | 2026-12-11 14:00 | A try-out (2026-12-11): with Overdrive made to pass its input along, a re-record (ABLECRAFT_WRITE_GOLDEN=1) stops before writing: 'runs that would check nothing (silent, or the input as it came): [overdrive, overdrive@moved]' |
| 89 | Medium | The device golden test checks nothing for 19 of its runs | 2026-12-07 23:05 | 2026-12-11 14:00 | A try-out (2026-12-11): with the generated test sample made silent, a re-record stops before writing and names cycle_blend, drum_kit, drum_sampler, the grain instruments and the other sample instruments |
| 398 | Low | The every-control test silently skips any device whose two renders differ | 2026-12-07 23:05 | 2026-12-11 14:00 | Test `every_control_changes_the_sound`, checked to fail with Overdrive given a little noise from the clock ('overdrive: sounds different each time') |
| 298 | Medium | The edit fuzz never plays most of the Sets it makes | 2026-12-08 16:11 | 2026-12-11 14:00 | Test `random_edits_keep_the_set_whole`, checked to fail with the fuzz's scene launches and playhead moves taken out ('the Sets it made were played: 6 notes') |
| 184 | Low | The edit fuzz copies #56's bug and cannot see that kind of damage | 2026-12-08 16:11 | 2026-12-11 14:00 | Test `the_check_catches_damage_the_fuzz_used_to_miss`, checked to fail with the Send-lane check, then the device-id check, taken out of `check()` |
| 454 | Low | The giant-Set report says it reopened whole after comparing only the track count | 2026-12-06 13:32 | 2026-12-11 14:00 | A try-out (2026-12-11): `--stress` with the giant Set made to lose one clip's notes on reading back reports '**It did not open whole.**' (the track count alone was the same) |
| 549 | Low | `--stress` exits 0 when the giant Set doesn't reopen whole (#186 again) | 2026-12-09 13:10 | 2026-12-11 14:00 | The same try-out: the report adds '**Problem:** the giant Set did not open whole after saving' (its only Problem line) and `--stress` exits 1 |
| 304 | Low | Re-recording the demo Set golden file fails without `tests/golden/` | 2026-12-07 23:05 | 2026-12-11 14:00 | A try-out (2026-12-11): with tests/golden/ moved away, re-recording `the_demo_set_renders_as_recorded` makes the folder and writes demo-set.json; with the create_dir_all taken out it fails with 'The system cannot find the path specified' |
| 189 | Low | The benchmark report says "best of three" but runs five | 2026-12-07 23:05 | 2026-12-11 14:00 | A text change: reading the code on 2026-12-11 shows the benchmark report's 'best of {ROUNDS} runs' taken from bench::ROUNDS, which the loops use (the device profile's 'best of three' matches its own three rounds) |
| 191 | Low | A test helper returns a constant that looks like a measurement | 2026-12-07 23:05 | 2026-12-11 14:00 | A test-helper change: reading the code on 2026-12-11 shows `quiet_after` returning only the peak, and the tests that use it pass |

## Build and release (12)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 557 | Medium | The Linux menu entry doesn't start AbleCraft when the install folder's path has a space, and a pipe or ampersand in it can stop the install | 2026-12-09 13:10 | 2026-12-11 08:40 | A try-out of install.sh in a scratch home folder (2026-12-09): an install folder with spaces and an ampersand gives a quoted Exec line; one with a dollar is refused |
| 314 | Low | The advice for opening the unsigned macOS app no longer works | 2026-12-08 18:13 | 2026-12-11 08:40 | A comment change: reading the diff shows package-macos.sh giving the macOS 15 steps (open once, then Privacy & Security > Open Anyway) and right-click > Open for older macOS |
| 98 | High | A commit whose tests fail is still published as the Latest release | 2026-12-08 18:18 | 2026-12-11 13:45 | CI run 48716619406 (Build on `b66a0fa`): the tests job failed and the release job was skipped; run 48788323755 (`5315132`): tests passed and the release went out after them |
| 13 | Medium | A release mixes builds from different commits | 2026-12-03 11:55 | 2026-12-11 13:45 | CI run 48788323755: release v0.3.0-5315132 holds the files built by that run from that one commit, all uploaded in the same seconds |
| 11 | Medium | A second macOS workflow builds every push twice | 2026-12-03 11:55 | 2026-12-11 13:45 | CI runs on 2026-12-10 and 2026-12-11: each push to main starts exactly two workflows, Build and Review - no second macOS build |
| 427 | Medium | The Windows release may not start on a PC without the Visual C++ runtime | 2026-12-08 19:03 | 2026-12-11 13:45 | A try-out (2026-12-11): the Windows exe of release v0.3.0-5315132 imports no C runtime DLL (no vcruntime, msvcp, api-ms-win-crt or ucrtbase), where release v0.3.0-b0988b6's imported VCRUNTIME140.dll and six api-ms-win-crt DLLs |
| 306 | Medium | The Linux AppImage needs glibc 2.38 or newer | 2026-12-08 19:03 | 2026-12-11 13:45 | CI run 48788323755: the linux job ran on ubuntu-22.04; a try-out (2026-12-11): the Linux program in release v0.3.0-5315132 asks for nothing newer than GLIBC_2.35 |
| 561 | Medium | A release can go out without the Windows installer its notes promise | 2026-12-09 13:10 | 2026-12-11 13:45 | CI run 48788323755: the windows job sets REQUIRE_INSTALLER: 1 and made the setup; a try-out (2026-12-11) of package-windows.sh with no ISCC: exit 1 with the message when REQUIRE_INSTALLER is set, exit 0 with a note when not |
| 562 | Low | Moving a Linux install with `--dir` leaves the old program behind when either version is unknown | 2026-12-09 17:45 | 2026-12-11 13:45 | A try-out (2026-12-11) of install.sh in a throwaway home: moved with --dir with the old version unknown, then the new one unknown, the old copy is gone each time; install.sh from `289c039` left it |
| 566 | Low | The Linux install writes an icon cache that can hide icons other apps add later | 2026-12-09 17:45 | 2026-12-11 13:45 | A try-out (2026-12-11) of install.sh in a throwaway home with a stand-in gtk-update-icon-cache: no cache is written on a first install, one already there is updated; install.sh from `289c039` wrote one |
| 100 | Medium | The Linux release is packed by an unpinned, unchecked download | 2026-12-08 19:53 | 2026-12-11 13:45 | CI run 48788323755: the linux job fetched appimagetool 1.9.1, it passed the SHA-256 check and the AppImage was made; a try-out (2026-12-11) with a stand-in download: a file that doesn't match is refused, not kept, and the script stops |
| 312 | Low | The AppImage script assumes x86_64 | 2026-12-08 18:13 | 2026-12-11 13:45 | A try-out (2026-12-11) of package-appimage.sh with a stand-in uname: aarch64 picks the aarch64 tool and its hash, armv7l stops with 'AppImages are made here for x86_64 and aarch64, not armv7l' |

## CI (10)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 4 | Medium | CI never ran the tests | 2026-12-03 02:32 | 2026-12-03 02:51 | First Review run: all tests pass (commit `044252c`) |
| 564 | Low | Once the review report is cut, the full report gets a heading above every item | 2026-12-09 17:45 | 2026-12-11 08:40 | A try-out of review-report.py with 2,000 made-up findings past the limit (2026-12-09): the full report has one heading per kind, not one per line |
| 309 | Medium | Third-party actions are pinned to movable tags | 2026-12-08 19:53 | 2026-12-11 13:45 | CI runs 48788323755 (Build) and 48788323693 (Review): every action is fetched by full commit SHA (checkout, rust-cache, rust-toolchain, upload-artifact, download-artifact, install-action) |
| 429 | Medium | Build scripts of vendored crates can read a token that can write issues | 2026-12-08 18:18 | 2026-12-11 13:45 | CI runs 48788323755 and 48788323693: every job that builds or tests checks out with persist-credentials: false (only Build's release job keeps it, and it runs no cargo); only Review's review job gets Issues: write, every other job Contents: read |
| 431 | Low | Builds and the clippy report change with every new Rust release | 2026-12-08 19:53 | 2026-12-11 13:45 | CI runs 48788323755 and 48788323693: every job installs and runs rustc 1.99.1 |
| 109 | Low | The fix-list issue never says whether the tests passed | 2026-12-08 18:18 | 2026-12-11 14:24 | A text change: reading on 2026-12-11 shows review.yml, review-report.py and the ISSUES file say the fix list holds the lints and the audit and the tests' result is on the run's page |
| 14 | Low | The review report points to a full list that does not exist | 2026-12-08 18:18 | 2026-12-11 14:24 | A try-out (2026-12-11) of review-report.py with 1,201 lint findings: the cut report's note names full.md, written with all 1,201; the d57bb02 script pointed to a full list that was never written |
| 108 | Low | A cut-off report keeps empty lint headings | 2026-12-08 18:18 | 2026-12-11 14:24 | The same try-out: no heading without items in the cut report; the d57bb02 script left two (redundant_clone, and a kind whose one item didn't fit) |
| 101 | Medium | If clippy cannot run, the fix list says "0 findings" | 2026-12-08 18:18 | 2026-12-11 14:24 | A try-out (2026-12-11): CLIPPY_STATUS=101 with no compiler messages gives 'clippy did not run (it stopped with status 101 ...)'; the d57bb02 script said '0 lint findings' |
| 99 | Medium | A branch name with a quote can overwrite or close another branch's fix list | 2026-12-08 18:18 | 2026-12-11 14:24 | A try-out (2026-12-11) of review.yml's lookup against this repository (read only): main's title finds issue 1; titles with quotes and a jq filter in the branch name find nothing |

## Tools and check scripts (7)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 102 | Medium | The check scripts cannot fail |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (round 114 of the refactor log) |
| 104 | Low | `single-instance-check.py` crashes with NameError when AbleCraft doesn't start |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (round 114 of the refactor log) |
| 110 | Low | `mcp-batch-undo-check.py` crashes on an error answer |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (round 114 of the refactor log) |
| 307 | Low | On Windows the single-instance check hands over to the person's own AbleCraft |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (round 114 of the refactor log) |
| 311 | Low | mcp-check crashes with a traceback instead of saying what failed |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (round 114 of the refactor log) |
| 315 | Low | capture-popups passes any extra word in a wheel step as a key flag | 2026-12-06 21:36 | 2026-12-11 13:45 | A try-out (2026-12-11) against the release build: the step wheel:400,300,0,1,bogus stops with 'a wheel step takes ctrl, shift or alt, not 'bogus'' |
| 111 | Low | `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire | 2026-12-06 21:36 | 2026-12-11 13:45 | A dead-code removal: the stale soundcraft-dsp part is gone (read on 2026-12-11) and the script, run without -Apply, lists vendor/crates correctly ('Nothing to remove') |

## Code quality (13)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 9 | Low | About 290 clippy findings, all style | 2026-12-04 16:20 | 2026-12-04 16:20 | `cargo clippy --all-targets` runs with no warnings (on Windows) |
| 489 | Low | `keep_take_room` carries `keep_pool`'s doc comment | 2026-12-09 08:32 | 2026-12-09 18:40 | A comment change: reading the diff shows keep_pool's doc comment back on keep_pool and keep_take_room with its own |
| 490 | Low | `Fft::process`'s doc says a short buffer is left as it is, but it is now zeroed | 2026-12-09 08:32 | 2026-12-09 18:40 | A comment change: reading the diff shows Fft::process's doc saying a short buffer is filled with silence |
| 481 | Low | `stems::separate`'s doc comment sits on `MAX_SECS` | 2026-12-07 15:42 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `stems::separate` with its own doc comment and `MAX_SECS` with its own |
| 145 | Low | The `TUNE` table is written but never read | 2026-12-05 20:24 | 2026-12-11 | Dead code and a comment: the code on 2026-12-11 has `TUNE` and `inst::set_tuning_table` gone, and the build and full test suite pass without them (the tuning table is `soundcraft_dsp`'s, which `mtof` reads) and `mtof`'s doc on `mtof` |
| 243 | Low | A settings doc comment sits on the wrong field | 2026-12-05 20:24 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows the Appearance trims comment on `brightness`, `default_midi_track` with its own |
| 339 | Low | `remap_track`'s doc comment starts with another function's text | 2026-12-04 15:43 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `delete_time_in`'s two lines on `delete_time_in` and `remap_track` with only its own doc |
| 351 | Low | `run_effect`'s doc comment sits on `fault` | 2026-12-04 15:43 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `run_effect`'s doc on `run_effect` and `fault` with its own |
| 359 | Low | `run_devices`' doc comment starts with a stray line about rack chains | 2026-12-05 20:24 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `run_devices`' doc starting with its own description, no line about rack chains |
| 399 | Low | Four doc comments sit on the wrong item | 2026-12-05 20:24 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `mtof`, `fexp`, `lfo_shape`, `hash_unit`, `effects()` and `instruments()` each with its own doc, and the MIDI Monitor's on `MMON_PARAMS` |
| 449 | Low | Three doc comments about the command catalog are out of date | 2026-12-05 20:24 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `command_run.rs` naming five keys, `commands.rs` saying the keys are dispatched in `command_run.rs`, and no "not commands here" comment |
| 450 | Low | The plug-in shutdown comment in `main.rs` sits above the graphics fallback | 2026-12-05 20:24 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows the plug-in shutdown comment above `plugins::finish`, after the graphics fallback |
| 467 | Low | Four more doc comments sit on the wrong item | 2026-12-07 01:41 | 2026-12-11 | A comment change: reading the code on 2026-12-11 shows `read_saved`, `CLICK_RHYTHMS`, `descendants`, `track_block`, `set_json_of`, `take_hosted_states` and `every_sample_the_set_uses_is_listed` each with its own doc |

