# AbleCraft: fixed and verified

Every review finding whose fix is in and has been shown to work, with how it was shown. The
findings still open, fixed in part or fixed but not yet verified are in [`ISSUES.md`](ISSUES.md);
the rules for both lists are there, under "How findings are tracked".

A finding moves here only once a test, a CI run or a try-out shows its fix works (or, for a
comment or text change, a reading of the diff shows it, said so in its row). Its number stays
the same, and its full write-up stays in git history under `review/`. A finding that comes back
is added to `ISSUES.md` under a new number that names the old one.

On 2026-12-07 this list holds 306 findings: 20 High, 160 Medium and 126 Low.

**Verified** is when the fix was shown to work; where no date was written down, it is the time
of the commit that took the finding off the open list (named after it).

## Audio engine (38)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 1 | High | A panic in a worker thread freezes the audio thread for good | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_panicking_device_never_stops_the_audio` |
| 17 | High | The arrangement loop drops notes on its first beat | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `the_arrangement_loop_plays_its_first_beat_every_time` |
| 204 | High | Recording plays at the wrong speed and pitch when input and output rates differ | 2026-12-04 07:33 | 2026-12-06 01:37, `8365079` | Test `an_input_at_another_rate_is_converted` |
| 227 | High | Device code outside the worker pool is still not guarded against panics | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `a_panicking_device_never_stops_the_audio`, `an_instrument_failing_on_a_note_is_switched_off` |
| 22 | Medium | An Arpeggiator switched off and on keeps released keys and bursts notes |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 203 | Medium | A delay or reverb can switch itself off before its echo comes out |  | 2026-12-07 21:40, `eece927` | Test `an_echo_waits_for_its_first_repeat` |
| 206 | Medium | Notes hang when a pitch-changing MIDI effect changes while a key is held |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 209 | Medium | Automation and modulators on a return track's devices do nothing |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_returns_devices_follow_automation_and_modulators` |
| 210 | Medium | An Arpeggiator Gate above 100 % makes repeated notes shorter |  | 2026-12-05 17:48, `20a6dd8` | Test `a_long_arpeggiator_gate_never_cuts_the_next_note` |
| 211 | Medium | MIDI Echo sends note-offs for echoes that never sounded, cutting later notes |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 212 | Medium | Devices on the Main track get automation late, no modulators and no sidechain |  | 2026-12-05 23:43, `2ad3cf7` | Test `mains_devices_get_modulators_and_their_sidechain` |
| 213 | Medium | Muting a chain in a MIDI Effect Rack while notes play leaves notes hanging |  | 2026-12-05 17:48, `20a6dd8` | Test `midi_effects_changed_mid_note_leave_nothing_hanging` |
| 221 | Medium | Starting just past the loop end fires up to a beat of notes at once | 2026-12-04 07:33 | 2026-12-06 01:53, `83e8dc5` | Test `a_wrap_from_past_the_loop_end_fires_no_burst` |
| 225 | Medium | A device that panics every block panics hundreds of times a second, and nobody is told | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `an_instrument_failing_on_a_note_is_switched_off` |
| 316 | Medium | A device inside a rack chain that panics is never switched off | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_panicking_device_never_stops_the_audio` |
| 319 | Medium | A slower tempo just past the loop end can still skip the loop's first note | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `the_loop_start_plays_when_the_tempo_drops_past_the_end` |
| 330 | Medium | The fix for #319 never takes effect: the loop-end flag is cleared before the wrap | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 332 | Medium | A playing clip stops when a copy with the same id is added before it | 2026-12-04 15:43 | 2026-12-06 01:37, `8365079` | Test `a_renumbered_clip_plays_on_and_a_look_alike_does_not` |
| 343 | Medium | An instrument that panics on a note or a modulator update is never switched off | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `an_instrument_failing_on_a_note_is_switched_off` |
| 344 | Medium | Switching off a crashed device can crash the interface | 2026-12-04 15:43 | 2026-12-06 01:53, `83e8dc5` | Test `a_device_failing_on_reset_is_retried_once` |
| 346 | Medium | After the output device changes rate, the Groove Pool is applied twice | 2026-12-04 15:43 | 2026-12-07 01:41, `b0988b6` | Test `a_new_output_rate_keeps_midi_out_and_the_groove` |
| 353 | Medium | The loop-end flag can outlive its block and fire a burst of notes on a later wrap | 2026-12-05 15:30 | 2026-12-06 01:53, `83e8dc5` | Test `a_wrap_from_past_the_loop_end_fires_no_burst` |
| 462 | Medium | MIDI Echo allocates on the audio thread as it remembers its echoes |  | 2026-12-07 01:41, `b0988b6` | Test `midi_echo_remembers_without_allocating` |
| 469 | Medium | A drum pad or kit-return effect that outputs NaN silences the kit for good |  | 2026-12-07 01:41, `b0988b6` | Test `a_nan_from_a_pad_effect_leaves_the_kit_playing` |
| 471 | Medium | 'N Bars' launches follow the wrong bars while the arrangement loop is on |  | 2026-12-07 01:41, `b0988b6` | Test `bar_quantization_follows_the_playhead_in_a_loop` |
| 472 | Medium | Switching off a whole rack leaves notes held by a Latch, Arpeggiator, Note Length or Echo inside it |  | 2026-12-07 01:41, `b0988b6` | Test `a_rack_switched_off_lets_go_of_its_latched_notes` |
| 5 | Low | The worker pool allocates on the audio thread every block | 2026-12-04 05:42 | 2026-12-07 13:12, `eb0e180` | Test `the_pool_asks_for_no_memory` |
| 214 | Low | Changing a track's MIDI To port during a note leaves it stuck on the old synth |  | 2026-12-05 17:48, `20a6dd8` | Test `notes_sent_out_always_end` |
| 215 | Low | Launching a scene also launches deactivated clips |  | 2026-12-05 17:48, `20a6dd8` | Test `a_scene_launch_skips_deactivated_clips` |
| 216 | Low | A return track's sends to other returns are silently dropped |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_return_sends_on_to_later_returns_only` |
| 217 | Low | Exporting the loop range leaves out notes that began before the loop | 2026-12-05 16:05 | 2026-12-06 01:57, `d1496dd` | Test `a_loop_export_chases_a_note_begun_before_it` |
| 345 | Low | A crashed device still counts its latency, so its track is out of time | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | Test `a_failed_device_or_rack_holds_nothing_back` |
| 350 | Low | Play can start a clip that was deactivated while the transport was stopped | 2026-12-04 15:43 | 2026-12-06 01:53, `83e8dc5` | Test `play_does_not_resume_a_deactivated_clip` |
| 355 | Low | A different clip with the same name, length and note count takes over the playing one mid-clip | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `a_renumbered_clip_plays_on_and_a_look_alike_does_not` |
| 357 | Low | A device whose `reset()` keeps panicking is retried on every edit, uncounted | 2026-12-05 15:30 | 2026-12-06 01:53, `83e8dc5` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 358 | Low | A crashed rack keeps running while Delay Compensation counts it as 0 | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | Test `a_failed_device_or_rack_holds_nothing_back` |
| 473 | Low | A Repeat clip with '1 Bar' quantization retriggers every 4 beats, not every bar |  | 2026-12-07 01:41, `b0988b6` | Test `a_repeat_clip_retriggers_on_the_bars` |
| 474 | Low | Note-offs from a timed MIDI effect being switched off can come after a later note-on |  | 2026-12-07 01:41, `b0988b6` | Test `let_go_note_offs_come_first` |

## Security and network (22)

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
| 7 | Low | A symbolic link in the MCP folder leads outside it |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_link_inside_the_folder_is_refused` |
| 31 | Low | The MCP server accepts `Origin: null` and a missing Host |  | 2026-12-05 23:43, `2ad3cf7` | Test `null_origins_and_missing_hosts_are_refused` |
| 32 | Low | A link in the Automation folder lets screenshots be written outside it |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_link_inside_the_folder_is_refused` |
| 125 | Low | The single-instance listener can be stalled or made to use up memory | 2026-12-05 22:43 | 2026-12-07 01:41, `b0988b6` | Test `idle_connections_dont_stop_the_hand_overs` |
| 199 | Low | At the Edit level an assistant can record from the microphone, which the permission text does not say |  | 2026-12-05 23:43, `2ad3cf7` | Test `every_action_has_a_level_or_is_held_back` |
| 200 | Low | The Allow window describes `file.new` as writing a file, but it replaces the open Set |  | 2026-12-05 23:43, `2ad3cf7` | Test `new_set_by_command_is_described_as_replacing` |
| 201 | Low | An assistant can still focus the browser search box through `navigate.browser` |  | 2026-12-05 23:43, `2ad3cf7` | Test `every_action_has_a_level_or_is_held_back` |
| 365 | Low | MCP tools count bars from 1 in `live_state` and from 0 everywhere else | 2026-12-05 16:46 | 2026-12-07 01:41, `b0988b6` | Test `live_state_counts_bars_from_zero` |
| 366 | Low | An MCP export that outlasts the HTTP wait keeps rendering and blocks every later export | 2026-12-05 16:46 | 2026-12-06 01:57, `d1496dd` | Test `an_export_past_its_deadline_stops` |
| 367 | Low | `set_tempo_key` turns any scale word other than 'minor' into major |  | 2026-12-05 17:48, `20a6dd8` | Test `edits_take_only_what_they_need` |
| 458 | Low | Eight idle connections still stop the single-instance listener for good |  | 2026-12-07 01:41, `b0988b6` | Test `idle_connections_dont_stop_the_hand_overs` |
| 463 | Low | Network Sync drops gossiped addresses on VPNs and LANs with public addresses |  | 2026-12-07 01:41, `b0988b6` | Test `gossip_keeps_vpn_and_same_subnet_addresses` |
| 466 | Low | Every MCP message, read-only ones too, makes the next edit run the full Set check |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |

## MIDI (5)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 360 | Medium | With EXT sync on, an external MIDI Start, Stop or Continue waits for the next redraw |  | 2026-12-05 23:43, `2ad3cf7` | Test `transport_messages_wake_the_window` |
| 438 | Medium | Quitting or turning the audio engine off leaves notes sounding on an external synth | 2026-12-05 16:05 | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 459 | Medium | Every Stop sends Sustain Off and All Notes Off to every MIDI output port |  | 2026-12-07 01:41, `b0988b6` | Test `notes_sent_out_always_end` |
| 460 | Medium | Reopening the output at another sample rate leaves notes hanging on an external synth |  | 2026-12-07 01:41, `b0988b6` | Test `a_new_output_rate_keeps_midi_out_and_the_groove` |
| 470 | Medium | After the output changes sample rate, MIDI clock out stops |  | 2026-12-07 01:41, `b0988b6` | Test `a_new_output_rate_keeps_midi_out_and_the_groove` |

## Interface (70)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 68 | High | Every save and autosave holds the audio lock while plug-ins give their state | 2026-12-04 05:42 | 2026-12-07 13:34, `4c07b09` | Test `saving_doesnt_wait_for_the_audio_lock` |
| 157 | High | Cut with notes selected can delete the whole clip | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 158 | High | Dropping a Set file on the window throws away unsaved changes | 2026-12-04 05:42 | 2026-12-07 13:34, `4c07b09` | Test `a_dropped_set_asks_before_it_opens` |
| 166 | High | Locate Missing Samples skips Undo and the save prompt | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 258 | High | Saving erases the stored state of a hosted plug-in that isn't running here | 2026-12-04 07:33 | 2026-12-07 13:34, `4c07b09` | Test `a_plugin_not_running_here_keeps_its_state` |
| 28 | Medium | A clip with a huge length freezes the window | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Test `huge_lengths_are_held_in_reach` |
| 65 | Medium | Deleting or inserting a scene while clips play switches tracks to other clips | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 69 | Medium | Capture Scene's copies share ids with the originals, so edits hit the wrong clip | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 73 | Medium | Typing "nan" as the tempo sets a NaN tempo | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `typed_values_must_be_finite_and_in_range` |
| 74 | Medium | Extract Chain on a return or main track deletes the chain | 2026-12-04 07:33 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 75 | Medium | The browser reads folders from disk every frame in Current Project and User Library |  | 2026-12-07 21:40, `eece927` | Test `folder_lists_and_dates_are_read_once` |
| 79 | Medium | A rack's Auto Select fills the undo history while you play | 2026-12-05 18:47 | 2026-12-07 13:34, `4c07b09` | Test `auto_select_adds_no_undo_step` |
| 159 | Medium | Cut on a group track loses the tracks inside it | 2026-12-05 19:27 | 2026-12-06 01:37, `8365079` | Test `a_group_is_copied_with_its_tracks` |
| 160 | Medium | Unfreezing after scene edits puts clips in the wrong scenes | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 163 | Medium | Hot-swap stays on after another Set is opened | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 164 | Medium | Import Audio with several files keeps only the last |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 169 | Medium | Arpeggiate on a very long note hangs or runs out of memory |  | 2026-12-07 01:41, `b0988b6` | Test `arpeggiate_is_bounded` |
| 170 | Medium | Rack macro mappings move to the wrong chain or device |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 106 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 171 | Medium | Stretch ×2 or /2 leaves the loop and markers behind |  | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 172 | Medium | Duplicate Loop ignores the loop start | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Test `duplicate_loop_copies_only_the_loop` |
| 173 | Medium | Collect All and Save collects nothing |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 282 | Medium | An effect dropped onto a frozen track is lost at Unfreeze | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 291 | Medium | Arpeggiate on a clip with many notes freezes the window |  | 2026-12-07 01:41, `b0988b6` | Test `arpeggiate_is_bounded` |
| 292 | Medium | Arpeggiate throws away probability, velocity range and MPE |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (refactor log, round 109; the test is not named there) |
| 293 | Medium | Duplicate Chain leaves nested devices sharing ids with the original | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `a_copy_points_at_its_own_devices` |
| 317 | Medium | After a scene insert or delete, the engine plays shifted slots against the old Set until the frame ends | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 322 | Medium | Deleting the scene whose clip is playing leaves its notes sounding | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 324 | Medium | Undo and Redo of a scene insert or delete still switch playing tracks to other clips | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_playing_clip_is_followed_by_its_id` |
| 325 | Medium | MIDI and key mappings to a clip slot or scene stay on the old row after a scene insert or delete | 2026-12-04 12:23 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 333 | Medium | A queued stop on an empty slot is not moved when scenes are inserted or deleted | 2026-12-04 15:43 | 2026-12-05 17:48, `20a6dd8` | Verified with #352 by its test (round 90 of the refactor log) |
| 352 | Medium | A stop queued on an empty slot becomes a clip launch when that scene is deleted |  | 2026-12-05 17:48, `20a6dd8` | Test `engine::a_playing_clip_is_followed_by_its_id` |
| 354 | Medium | Edits made without the mouse reach the engine before they are checked | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 402 | Medium | Cut on a Shift-selected block of clip slots copies one clip but deletes them all |  | 2026-12-07 21:40, `eece927` | Test `cut_and_paste_take_only_what_they_hold` |
| 404 | Medium | Ungroup on a rack can stack several instruments on one track and drops the chain mix and macros | 2026-12-06 13:44 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 417 | Medium | Expand All Folders leaves nested folders closed |  | 2026-12-05 23:43, `2ad3cf7` | Test `expand_all_opens_every_level` |
| 418 | Medium | The metronome's '1 Bar' rhythm keeps the bar length from when it was picked |  | 2026-12-05 23:43, `2ad3cf7` | Test `a_one_bar_click_follows_the_time_signature` |
| 419 | Medium | Files added to a Places folder never appear until AbleCraft restarts | 2026-12-05 21:59 | 2026-12-07 13:34, `4c07b09` | Test `opening_a_section_again_reads_its_folders_afresh` |
| 457 | Medium | Edits from menus, keys, typed fields and mapped controllers get only the quick repairs again |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 33 | Low | Settings > MCP can crash on a hand-edited token | 2026-12-05 22:43 | 2026-12-07 01:41, `b0988b6` | Tests in `mcp_live::token_preview_tests`, checked to fail without the fix |
| 70 | Low | Hot-swap can put an instrument on an audio track, or a second one on a MIDI track |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 71 | Low | Dragging a track header in Session View ignores groups |  | 2026-12-07 21:40, `eece927` | Test `a_dragged_group_moves_whole` |
| 72 | Low | Deleting a device leaves its automation lanes and modulator targets behind |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 78 | Low | The Date Modified column asks the disk for every file's date every frame |  | 2026-12-07 21:40, `eece927` | Test `folder_lists_and_dates_are_read_once` |
| 81 | Low | The Rename dialog can rename the wrong clip or track if the Set changes | 2026-12-06 15:28 | 2026-12-07 13:34, `4c07b09` | Test `rename_closes_when_the_set_changes` |
| 179 | Low | Edit MIDI Map from the menu leaves Key Map on | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 197 | Low | The MPE tab freezes the window on a Set with a time signature of 0 | 2026-12-05 15:30 | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 202 | Low | While an assistant waits for a change, the interface takes the engine lock ten times a second |  | 2026-12-07 21:40, `eece927` | Test `live_state_counts_bars_from_zero` |
| 284 | Low | Paste Device puts MIDI effects on audio tracks and anything on frozen tracks |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 285 | Low | Tracks made from a saved default track keep the original's modulator targets |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 286 | Low | Narrow Grid from a 1-bar grid always jumps to 2 beats |  | 2026-12-07 21:40, `eece927` | Test `narrowing_a_bar_grid_goes_finer` |
| 287 | Low | The selected locator index goes stale when locators are added or removed |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 288 | Low | Duplicate on a group track copies only the empty group | 2026-12-05 19:27 | 2026-12-06 01:37, `8365079` | Test `a_group_is_copied_with_its_tracks` |
| 296 | Low | Deleting a chain above the selected one selects a different chain | 2026-12-06 14:23 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 297 | Low | An extreme number in a bar.beat.sixteenth field overflows | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `typed_values_must_be_finite_and_in_range` |
| 328 | Low | A menu action queued in the same frame as a dropped Set hits the new Set | 2026-12-04 12:23 | 2026-12-07 13:34, `4c07b09` | Test `a_dropped_set_asks_before_it_opens` |
| 335 | Low | Edits made without a mouse button held still run the full check every frame | 2026-12-05 16:05 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 337 | Low | The end of a drag can reach the undo history without the full check | 2026-12-04 15:43 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 405 | Low | Dragging an arrangement clip can leave two clips playing over each other on one lane |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 407 | Low | Dragging a playing session clip to the empty area makes a new track and stops the clip |  | 2026-12-07 21:40, `eece927` | Test `a_playing_clip_moved_to_a_new_track_keeps_playing` |
| 409 | Low | Duplicate Time with a time selection moves the loop brace | 2026-12-05 19:27 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 411 | Low | Copy to Arrangement during a count-in places the clip before the song start | 2026-12-05 19:27 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 412 | Low | Copied notes can be pasted into an audio clip, where they stay hidden but are saved |  | 2026-12-07 21:40, `eece927` | Test `cut_and_paste_take_only_what_they_hold` |
| 413 | Low | Snap to Scale adds an undo step and marks the Set unsaved when no note moved | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 420 | Low | Options > Edit Key Map opens Settings every time, even when turning Key Map off | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 422 | Low | Extract Chain can make an audio track with MIDI effects, or a track with two instruments | 2026-12-06 13:44 | 2026-12-07 13:12, `eb0e180` | Test `rack_edits_keep_the_chain_rules` |
| 440 | Low | Enter in the Arrangement can launch a Session clip | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 441 | Low | Choosing another Play or Record key in Settings does not free Space or F9 | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 442 | Low | Launch Quantization '1 Bar' (Ctrl+9) keeps the bar length from when it was pressed | 2026-12-05 20:24 | 2026-12-06 01:37, `8365079` | Test `bar_quantization_follows_the_time_signature` |
| 445 | Low | Insert Silence and Paste Time run outside the Arrangement from the menu bar or `app.command` | 2026-12-05 19:27 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 477 | Low | An edit made just after moving a mapped control is merged into the control's undo step |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |

## Files (50)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 34 | High | Opening a Set or preset with bad loop values crashes AbleCraft | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_set_opens_without_a_crash` |
| 36 | High | On Windows, a Set or SFZ can make AbleCraft send your sign-in to another computer | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `network_paths_from_files_are_refused` |
| 113 | High | A Live Set with a grouped return track crashes AbleCraft | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_set_opens_without_a_crash` |
| 219 | High | On Windows, `\??\` paths still let a Set reach another computer | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `network_paths_from_files_are_refused` |
| 226 | High | A Set whose samples are on another network share reopens silent, and saving keeps it that way | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `network_paths_from_files_are_refused` |
| 437 | High | A Set file can give a note a pitch above 127, which can crash the audio thread |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 3 | Medium | A compressed Set or preset can unpack to any size (gzip bomb) | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `a_compressed_file_is_unpacked_only_up_to_the_limit` |
| 35 | Medium | A Set can load with a NaN tempo, volume or setting | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 37 | Medium | A small Set can use up all memory through its track and scene counts | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 38 | Medium | A small SFZ can hang AbleCraft or use up its memory | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_hostile_sfz_is_bounded` |
| 39 | Medium | A Set with many missing samples can freeze AbleCraft while it opens |  | 2026-12-07 21:40, `eece927` | Test `missing_samples_are_found_from_one_walk` |
| 40 | Medium | Load IR on a return or main track always fails |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 41 | Medium | Loading a second SoundFont can replace the samples a saved Set uses |  | 2026-12-07 21:40, `eece927` | Test `fonts_of_one_name_keep_their_own_samples` |
| 114 | Medium | A Set can load notes with a NaN or huge start or length | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 115 | Medium | A Set's audio clip can play at infinite or NaN gain or pitch | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 116 | Medium | An SFZ with a "nan" value loads a zone that outputs NaN | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_sfz_is_bounded` |
| 117 | Medium | A Scala tuning file can set NaN or infinite pitches | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `a_tuning_with_pitches_out_of_range_is_refused` |
| 119 | Medium | A large SFZ can freeze AbleCraft while it is read | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_hostile_sfz_is_bounded` |
| 218 | Medium | A single SFZ define can still use up all memory before the size check runs | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `a_hostile_sfz_is_bounded` |
| 232 | Medium | Opening a Set decodes the same sample again for every clip that uses it |  | 2026-12-07 21:40, `eece927` | Test `a_file_in_use_is_decoded_once` |
| 236 | Medium | Convert to New MIDI Track can put two instruments on one track |  | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 237 | Medium | Dragging a SoundFont or SFZ over an audio track reads the whole file on the UI thread |  | 2026-12-07 21:40, `eece927` | Test `only_presets_are_read_for_their_kind` |
| 347 | Medium | Huge warp marker times in a Live Set can put NaN into the mix | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `early_notes_main_automation_and_warp_markers` |
| 348 | Medium | Notes before a MIDI clip's beat 0 are lost when a Live Set is opened | 2026-12-04 15:43 | 2026-12-04 15:43 | Test `early_notes_main_automation_and_warp_markers` |
| 349 | Medium | The Main track's automation is not imported from a Live Set | 2026-12-04 15:43 | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 356 | Medium | Tempo automation from a Live Set is still dropped |  | 2026-12-05 17:48, `20a6dd8` | Test `als::early_notes_main_automation_and_warp_markers` |
| 371 | Medium | Samples from a rack preset without usable drum branches land on MIDI notes 0, 1, 2… |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 372 | Medium | A Multi Sampler zone in a Set or preset can play at infinite gain |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 373 | Medium | Loading a SoundFont decodes the same sample again for every region that uses it |  | 2026-12-07 21:40, `eece927` | Test `a_file_in_use_is_decoded_once` |
| 374 | Medium | A `//` comment containing `/*` swallows the rest of an SFZ file |  | 2026-12-07 01:41, `b0988b6` | Test `comments_and_loop_points_are_read` |
| 375 | Medium | SFZ loop points and sample offsets are ignored |  | 2026-12-07 01:41, `b0988b6` | Test `comments_and_loop_points_are_read` |
| 378 | Medium | Presets, kits, grooves and tunings that are not gzip-compressed are read with no size limit |  | 2026-12-07 01:41, `b0988b6` | Test `text_past_the_limit_is_refused` |
| 400 | Medium | Freezing a track again overwrites the render that undo steps and duplicates still point to | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | Test `each_freeze_writes_its_own_render` |
| 42 | Low | A hostile SoundFont can fill the disk |  | 2026-12-07 01:41, `b0988b6` | Test `a_font_writes_only_so_much` |
| 43 | Low | Separate Stems on a long file can run out of memory |  | 2026-12-07 01:41, `b0988b6` | Test `long_recordings_are_refused_by_stems_and_convert` |
| 120 | Low | Convert to MIDI freezes the window on a long clip |  | 2026-12-07 01:41, `b0988b6` | Test `long_recordings_are_refused_by_stems_and_convert` |
| 122 | Low | A groove file's values are not checked | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `a_groove_file_out_of_range_is_refused` |
| 123 | Low | A Set's song positions are not limited | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 124 | Low | A huge GlobalQuantisation crashes debug builds | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 230 | Low | A Set past 512 MB unpacked can report bad text instead of "too big" |  | 2026-12-07 01:41, `b0988b6` | Test `a_cut_inside_a_character_is_still_too_big` |
| 238 | Low | A huge octave in an SFZ note name overflows |  | 2026-12-05 17:48, `20a6dd8` | Test `model::bad_values_from_a_file_are_repaired` |
| 239 | Low | Two SoundFont samples differing only in rate are written to the same file |  | 2026-12-07 01:41, `b0988b6` | Test `two_rates_of_one_stretch_are_two_files` |
| 240 | Low | Automation point times from a Live Set are not limited | 2026-12-05 15:30 | 2026-12-06 01:37, `8365079` | Test `bad_numbers_in_a_live_set_are_kept_out` |
| 241 | Low | A key written with a capital M for major is read as minor |  | 2026-12-07 01:41, `b0988b6` | Test `library::keys_and_genres_from_names` |
| 341 | Low | The count of samples on another computer stops at 64 | 2026-12-04 15:43 | 2026-12-07 01:41, `b0988b6` | Test `samples_on_another_computer_are_counted_right` |
| 377 | Low | An SFZ root key pushed outside 0–127 by `transpose` plays at the wrong pitch |  | 2026-12-07 01:41, `b0988b6` | Test `sfz::a_root_pushed_past_the_keys_keeps_its_pitch` |
| 379 | Low | Export MIDI Clip ignores the clip's start marker and loop |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (refactor log, round 109; the test is not named there) |
| 408 | Low | Opening a huge `.ablecraft` file can use up all memory |  | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 465 | Low | Sets saved with the old '1 Bar' launch quantization keep a fixed beat grid |  | 2026-12-07 01:41, `b0988b6` | Test `an_old_one_bar_launch_quantization_is_read_as_one_bar` |
| 475 | Low | Every Freeze and Bounce writes new render files that are never deleted |  | 2026-12-07 21:40, `eece927` | Test `unused_renders_are_deleted` |

## Instruments and effects (55)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 44 | High | Automating the Convolution Reverb rebuilds it on the audio thread every block | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `a_control_moved_while_playing_builds_off_the_audio_thread` |
| 46 | Medium | Pitch Correct does nothing at 96 kHz and above |  | 2026-12-07 21:40, `eece927` | Test `pitch_correct_works_at_96_khz` |
| 47 | Medium | One NaN sample stays in the effects' feedback loops for good |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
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
| 244 | Medium | One NaN sample in an impulse response makes the Convolution Reverb output NaN for good | 2026-12-05 15:30 | 2026-12-06 01:53, `83e8dc5` | Test `convo::a_nan_in_the_response_is_silence` shows the reverb stays free of NaN; it also passes without the new guard, as the filters zero a NaN themselves |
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

## Song model and editing (47)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 54 | High | Cut, Delete, Insert and Paste Time leave tempo, Main, return and take lanes behind | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `time_edits_move_every_lane` |
| 55 | High | Take lanes and samples inside racks are silent after a Set is reopened | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `reopening_loads_takes_racks_and_frozen_tracks` |
| 146 | High | A frozen track saved, reopened and unfrozen comes back silent | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `reopening_loads_takes_racks_and_frozen_tracks` |
| 56 | Medium | Deleting a return leaves sends, send automation and mappings on the wrong return | 2026-12-04 07:33 | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 57 | Medium | Paste Time puts automation on whichever lane is in the same position | 2026-12-04 05:42 | 2026-12-04 05:42 | Test `time_edits_move_every_lane` |
| 58 | Medium | A Set can hand out duplicate ids, and a 0 time signature or tempo is not repaired | 2026-12-04 12:23 | 2026-12-06 01:37, `8365079` | Test `fix_repairs_ids_tempo_signatures_and_deep_racks` |
| 59 | Medium | Changing a warped clip's BPM leaves its warp markers behind |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 61 | Medium | Insert MIDI Clip crashes when the Set has no tracks | 2026-12-04 05:42 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 64 | Medium | A pasted or duplicated track's automation and modulators still point at the original's devices | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `a_copy_points_at_its_own_devices` |
| 147 | Medium | Inserting a track can move another track's routing onto the new track |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 148 | Medium | Save as Default Set drops hosted plug-ins' settings | 2026-12-04 07:33 | 2026-12-07 13:34, `4c07b09` | Saves through the same path as #258, tested by `a_plugin_not_running_here_keeps_its_state` |
| 150 | Medium | Dragging an MPE point crashes on a Set with points out of order | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `expression_points_are_tidied` |
| 151 | Medium | A small hostile MIDI file can hang Import MIDI File | 2026-12-04 07:33 | 2026-12-07 01:41, `b0988b6` | Test `midi_import_is_bounded_and_keeps_its_clips` |
| 152 | Medium | Devices two racks deep in an older Set can crash the device panel | 2026-12-04 05:42 | 2026-12-06 01:37, `8365079` | Test `fix_repairs_ids_tempo_signatures_and_deep_racks` |
| 263 | Medium | The 3-minute demo's drum fill bars play only four kicks |  | 2026-12-05 23:43, `2ad3cf7` | Test `the_fill_bars_play_the_roll` |
| 264 | Medium | Delete, Cut, Insert and Paste Time bend automation outside the edited range | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 265 | Medium | Slice to New MIDI Track can make a track with two instruments |  | 2026-12-07 01:41, `b0988b6` | Covered by existing tests, with the wiring checked by reading |
| 267 | Medium | Delete Time drops the time signature in force after the cut | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 268 | Medium | Cut Time then Paste Time loses the range's time signatures and locators | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 269 | Medium | A Set with time signature changes out of order gets wrong bars | 2026-12-04 07:33 | 2026-12-04 07:33 | Test `time_edits_keep_edges_signatures_and_locators` |
| 270 | Medium | A Set with an id near the maximum crashes debug builds or reuses ids | 2026-12-04 07:33 | 2026-12-06 01:37, `8365079` | Test `a_set_with_ids_out_of_range_is_refused` |
| 271 | Medium | Every loaded sample is kept in memory twice |  | 2026-12-07 21:40, `eece927` | Test `a_sample_is_held_once` |
| 320 | Medium | Paste Time and Duplicate Time can start or leave the pasted piece in the wrong time signature | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `time_edits_keep_edges_signatures_and_locators` |
| 323 | Medium | A copied track's clip envelopes still name the original's devices | 2026-12-04 12:23 | 2026-12-04 12:23 | Test `a_copy_points_at_its_own_devices` |
| 336 | Medium | A copied frozen track keeps the source track's device ids in its frozen original | 2026-12-04 15:43 | 2026-12-06 01:37, `8365079` | Test `a_copied_frozen_track_gets_ids_of_its_own` |
| 380 | Medium | Clip envelopes on a send drive the wrong return after a return is deleted |  | 2026-12-05 17:48, `20a6dd8` | Tests named in round 90 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 381 | Medium | Cut Time then Paste Time loses the take-lane recordings in the range |  | 2026-12-05 23:43, `2ad3cf7` | Test `time_edits_keep_edges_signatures_and_locators` |
| 382 | Medium | Consolidate brings back the notes of deactivated clips |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (refactor log, round 109; the test is not named there) |
| 383 | Medium | Moving to another track keeps the old track's device number selected | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 401 | Medium | Unfreeze throws away the name, group, routing and automation changed while the track was frozen | 2026-12-05 17:28 | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 403 | Medium | Notes recorded into the right half of a split arrangement clip land in a part that never plays |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 464 | Medium | A duplicated or pasted group keeps its sidechains on the original tracks |  | 2026-12-07 01:41, `b0988b6` | Test `a_copied_group_keys_from_its_own_tracks` |
| 62 | Low | Consolidate keeps notes that are never heard |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (refactor log, round 109; the test is not named there) |
| 63 | Low | Grouping tracks from different groups splits another group |  | 2026-12-05 23:43, `2ad3cf7` | Test `grouping_across_groups_keeps_each_group_whole` |
| 149 | Low | In the small demo Set, editing a duplicated clip jumps to its twin |  | 2026-12-05 23:43, `2ad3cf7` | Test `the_demo_clips_have_ids_of_their_own` |
| 154 | Low | Consolidating MIDI clips drops their groove and envelopes |  | 2026-12-07 01:41, `b0988b6` | A test checked to fail with its fix taken out (refactor log, round 109; the test is not named there) |
| 228 | Low | `Song::fix` still misses the device ids inside a frozen track's original | 2026-12-04 12:23 | 2026-12-06 01:37, `8365079` | Test `fix_repairs_ids_tempo_signatures_and_deep_racks` |
| 273 | Low | Changing a warped clip's BPM leaves its clip envelopes behind |  | 2026-12-07 01:41, `b0988b6` | Tests named in round 109 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 274 | Low | The File Manager leaves out most of the samples a Set uses |  | 2026-12-05 23:43, `2ad3cf7` | Test `every_sample_the_set_uses_is_listed` |
| 275 | Low | The solo shortcut does not unsolo return tracks | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 276 | Low | The arm shortcut on a return or Main adds an empty undo step | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 384 | Low | Automation on a device in a drum kit's return chain has no name, start value or effect |  | 2026-12-07 01:41, `b0988b6` | Test `device_ids_and_macro_places_stay_right` |
| 385 | Low | The selection check hashes every note of the selected clip each frame |  | 2026-12-07 21:40, `eece927` | Test `an_idle_frame_checks_nothing_again` |
| 386 | Low | Consolidate Time to New Scene adds an empty scene when there is nothing to consolidate | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 387 | Low | Import MIDI File in Session View loses the clips when the Set has no scenes |  | 2026-12-07 01:41, `b0988b6` | Test `midi_import_is_bounded_and_keeps_its_clips` |
| 388 | Low | With a return or the Main track selected, the next- and previous-track keys jump to the wrong track | 2026-12-05 18:47 | 2026-12-07 01:41, `b0988b6` | Tests named in round 108 of `docs/CRAFT-LIBS-REFACTOR.md`, each checked to fail without its fix |
| 478 | Low | Grouping tracks from two sub-groups of one group takes them out of that group |  | 2026-12-07 01:41, `b0988b6` | Test `grouping_from_two_sub_groups_stays_in_their_group` |

## Tests and startup (12)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 88 | Medium | `--export` can export the demo song instead and still report success |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (refactor log, round 109) |
| 300 | Medium | `--export` writes only the loop when the Set was saved with the loop on |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (refactor log, round 109) |
| 87 | Low | A second launch drops `--control` and `--arrangement` |  | 2026-12-07 01:41, `b0988b6` | Test `a_second_launch_hands_its_sets_over` |
| 92 | Low | Command-line typos are read as Set names |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (refactor log, round 109) |
| 185 | Low | Command-line options take the next option as their value |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (refactor log, round 109) |
| 186 | Low | `--stress` and `--profile` hide write errors and problems |  | 2026-12-07 01:41, `b0988b6` | Test `an_unwritable_report_fails` |
| 187 | Low | With several Sets on the command line, only the last opens |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (refactor log, round 109) |
| 188 | Low | An unknown ABLECRAFT_GRAPHICS value quietly means OpenGL |  | 2026-12-07 01:41, `b0988b6` | Test `the_graphics_variable_is_read_in_any_case` |
| 301 | Low | `--export` writes WAV data under any unknown extension |  | 2026-12-07 01:41, `b0988b6` | Tests in `main::cli_tests`, and tried with the release build (refactor log, round 109) |
| 453 | Low | The edit fuzz's check passes notes with zero or negative lengths and clips with a NaN offset |  | 2026-12-07 01:41, `b0988b6` | Test `the_check_catches_bad_notes_and_offsets` |
| 455 | Low | The benchmark reports a device it could not create as costing nothing |  | 2026-12-07 01:41, `b0988b6` | Test `a_missing_device_is_not_measured` |
| 456 | Low | The golden comparison measures every difference against the loudest value of both channels |  | 2026-12-07 01:41, `b0988b6` | Test `a_changed_sound_is_caught` |

## CI (1)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 4 | Medium | CI never ran the tests | 2026-12-03 02:32 | 2026-12-03 02:51 | First Review run: all tests pass (commit `044252c`) |

## Tools and check scripts (5)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 102 | Medium | The check scripts cannot fail |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (refactor log, round 109) |
| 104 | Low | `single-instance-check.py` crashes with NameError when AbleCraft doesn't start |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (refactor log, round 109) |
| 110 | Low | `mcp-batch-undo-check.py` crashes on an error answer |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (refactor log, round 109) |
| 307 | Low | On Windows the single-instance check hands over to the person's own AbleCraft |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (refactor log, round 109) |
| 311 | Low | mcp-check crashes with a traceback instead of saying what failed |  | 2026-12-07 01:41, `b0988b6` | Check scripts run against the release build: PASS, exit 0; the failure path seen with exit 1 (refactor log, round 109) |

## Code quality (1)

| # | Priority | Finding | Fixed | Verified | How verified |
|---|---|---|---|---|---|
| 9 | Low | About 290 clippy findings, all style | 2026-12-04 16:20 | 2026-12-04 16:20 | Test `cargo clippy --all-targets` (no warnings on Windows) |
