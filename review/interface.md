# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

### - [x] 424. An effect added to an empty drum pad names its chain after the wrong note (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. An effect added to an empty drum pad names its chain after the pad's note (`KIT_BASE_NOTE + i`).
- **Note:** 2026-12-11 15:23 UTC. 2026-12-11: no test can tell the fix apart today: KIT_BASE_NOTE is 0, so the old name (note_name(i)) and the new one (note_name(KIT_BASE_NOTE + i)) are the same; a test adding an effect to an empty pad passed with the old line put back.

`src/kitview.rs:535`: the fallback name is `note_name(i as u8)` with i the pad index, not the pad's note `KIT_BASE_NOTE + i`, so '+ Add Pad Effect' on pad C1 titles the effect 'C-2 · Reverb'.

**Fix:** `note_name(crate::fx::KIT_BASE_NOTE + i as u8)`.

### - [x] 531. Velocity Ramp uses the old values on the frame they are dragged or reset (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)
- **Fixed:** 2026-12-09 16:40 UTC, on top of commit `289c039`. Velocity Ramp uses the values as set this frame (a reset or drag included).
- **Note:** 2026-12-13 UTC. No test can tell the fix apart: the Ramp button is drawn before the two value fields, and one pointer can't click Ramp and drag or double-click a field in the same frame, so the old and new values are always equal when Ramp is clicked. Verify by reading in a review, or leave it as read.

`src/clippanel.rs:1305`: the ramp loop uses `ra`/`rbv`, read before the drag, instead of `na`/`nb`, so double-clicking the first value to reset it and clicking Ramp in the same frame gives the notes the old range.

**Fix:** Use `na` and `nb` in the ramp calculation.

### - [x] 603. Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:06 UTC, commit `74057b7` (medium review of part 2)
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. Plug-in keys are read from the system only when the window in front isn't one of AbleCraft's own (is_ablecraft_window: the main window, the Console, the second window).
- **Note:** 2026-12-17 22:58 UTC. Checked: own windows are told apart by the title prefix "AbleCraft" (`src/plugkeys.rs:27`), so a plug-in whose own name starts with "AbleCraft" would lose its computer-keyboard notes; no such plug-in exists today.

`src/plugkeys.rs:22`: `own_other_window_in_front` returns true for any window of this process, so `plugin_keys_on` only sees that the main viewport isn't focused and reads the note keys from the system. Example: with a plug-in editor open, the person pops out the Console (View > Console > Pop Out) and types "saw" into its Find box; each letter is also read through `GetAsyncKeyState` and plays a note on the selected track.

**Fix:** check that the foreground window is one of the open plug-in editors (compare with the `plug_editors` handles), or exclude every egui viewport's window.

### - [x] 668. The take-lanes button in an Arrangement track header does nothing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 17:33 UTC, on top of commit d4b3facf. The Arrangement track header's write-back copies show_takes too, so the take lanes button shows and hides them
- **To verify:** arrange::arr_edit_tests::header_solo_is_exclusive_and_the_take_lanes_button_works (fails without the write-back: the take lanes don't change)

`src/arrange.rs:2714`: The click sets `nt.show_takes` and `changed`, but the write-back at lines 2763-2779 copies mute, solo, arm, volume, pan, sends, routing and monitor and never `show_takes`, so the change is lost and an empty undo step is made. Example: clicking the take-lanes button marks the Set modified but take lanes neither show nor hide; only the track menu or the shortcut works.

**Fix:** Add `d.show_takes = nt.show_takes;` to the write-back block.

### - [x] 669. A sample or clip dropped on a frozen or group track goes in, and is lost at Unfreeze (#282's fix doesn't cover clips) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 12:37 UTC, on top of commit `6a58b2e0`. A new `App::no_clips_here` says why a frozen or group track takes no new clip; `add_item` refuses a Sample or Clip aimed at such a track (drop or double-click, onto the track, a slot or a lane) with that message, and `clip_to_arrangement` and `duplicate_selected`'s Slot branch do the same.
- **To verify:** `app::app_tests::frozen_and_group_tracks_take_no_new_clips`: a sample dropped on a frozen audio track's slot and lane, a clip copied to a frozen track's Arrangement or duplicated there, and a sample dropped on a group: nothing goes in. The builder saw it fail with the guard off.
- **Re-checked:** 2026-12-20 10:58 UTC, still present (`src/app.rs:3481`): the browser's drop and double-click never call `drop_ok` (medium review of part 6a, commit `156ab2cb`)

`src/app.rs:7102`: `handle_drop` calls `add_item` on the drop zone under the pointer without checking `drop_ok`, which only lights the column, and `add_item` doesn't refuse frozen or group tracks for Sample or Clip items, unlike `move_session_clip` and `paste`. The same guard is missing in `clip_to_arrangement` (line 3018, Copy to Arrangement) and the Slot branch of `duplicate_selected` (line 2980). Example: a sample dropped on a frozen track goes into its slot; Unfreeze restores the original slots and the dropped clip is gone without a word; on a group it is never drawn.

**Fix:** Check `drop_ok(item, ti)` before `add_item` for track, slot and lane targets, and refuse frozen or group tracks in `add_item`, `clip_to_arrangement` and `duplicate_selected`'s Slot branch.

### - [x] 670. Delete or Cut from an Arrangement clip's right-click menu also removes the Ctrl-picked clips (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 12:41 UTC, on top of commit `7792f290`. A right-click on an Arrangement clip that isn't among the Ctrl-picked clips clears that pick first, as a left click does, so its menu's Delete and Cut take that clip alone.
- **To verify:** `arrange::menu_delete_tests::a_right_clicked_clips_delete_leaves_the_picked_ones`: two clips Ctrl-picked, a third right-clicked and Delete chosen: only the third goes. The builder saw it fail with the clearing off (all three went).

`src/arrange.rs:807`: A left click on an unpicked clip clears `multi` (lines 723-726), but the right-click path doesn't, and `delete_selected` removes `sel.multi()` plus the focused clip. Example: Ctrl+click clips A and B, right-click clip C on another lane, choose Delete: A, B and C are deleted.

**Fix:** In the `secondary_clicked` branch, clear `sel.multi_mut()` when `(ti, ci)` is not already in it.

### - [x] 671. Group to Drum Kit is offered for a Convolution Reverb and puts an instrument among audio effects (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 12:45 UTC, on top of commit `42164f54`. A new `detail::can_group_to_kit` (an instrument playing a sample) decides both whether Group to Drum Kit is offered in the device's menu and whether the action runs; otherwise it says why.
- **To verify:** `detail::group_kit_tests::only_a_sample_playing_instrument_groups_to_a_kit`: a One-Shot Sampler with a hit may become a kit; a Convolution Reverb with an impulse response, and a sampler with no sample, may not. The builder saw it fail with the old rule (any device holding a sample).

`src/detail.rs:222`: The item is enabled for any device whose `sample` holds data, which includes the reverb's impulse response, and action `a == 4` swaps the device for a `drum_kit` instrument in place without checking chain order or track kind. Example: a Convolution Reverb with an IR on an audio track or a return, Group to Drum Kit: a drum kit now sits among the audio effects; on a MIDI track with a synth it is a second instrument after the effects.

**Fix:** Enable the item and run the action only for instruments (`d.is_instrument()`), or check the result with `can_move`/`put_device`.

### - [x] 672. The Arm buttons work on frozen tracks, and what is recorded is lost at Unfreeze (#616's fix doesn't cover the buttons) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 12:51 UTC, on top of commit `264f99cb`. The mixer strip's Arm button (and its MIDI-mapping spot) and the Arrangement header's Arm button are drawn only for a track that is neither a group nor frozen, as `arm_selected` already refused.
- **To verify:** `session::menu_delete_tests::a_frozen_tracks_strip_has_no_arm_button` and `arrange::menu_delete_tests::a_frozen_track_has_no_arm_button`: a frozen track has no Arm button in the mixer or the Arrangement header, a track that isn't frozen has one. The builder saw both fail with the check taken out.

`src/session.rs:2380`: The mixer strip's Arm button and the Arrangement header's (arrange.rs:2641) are guarded only by `!t.is_group`, while `arm_selected` refuses frozen tracks and says their arm buttons aren't shown. Example: freeze a track, click its Arm button and record: takes go into the frozen track's arrangement or a slot, and Unfreeze restores the original clips, losing the recording.

**Fix:** Add `t.frozen.is_none()` to both arm-button conditions.

### - [x] 673. A drop into the empty space for a new track puts the new track inside the last group (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 12:57 UTC, on top of commit `20572c5f`. A new `App::insert_track_at_end` makes the track at the Set's end, outside every group; the drops into the empty space (NewTrack, NewTrackRow, NewTrackAt) use it in `move_session_clip`, `place_device` (both places), and `add_item`'s Sample and Clip branches, instead of picking the last track and inserting beside it.
- **To verify:** `app::app_tests::a_new_track_from_the_empty_space_is_in_no_group`: with the Set's last tracks a group and its member, a sample, an instrument and a session clip dropped into the empty space each make a track in no group. The builder saw it fail with the old placement.

`src/app.rs:2745`: The drop selects the last track and calls `insert_track`, which gives the new track the selected track's `group`. The same pattern is in `place_device` (lines 3199, 3209) and the Sample branch of `add_item` (line 3496). Example: the Set's last tracks are inside group G; dragging a clip, sample or instrument right of the tracks makes a new member of G, routed into G and hidden when G is folded.

**Fix:** For NewTrack, NewTrackRow and NewTrackAt targets, append the track at the top level (`song.add_track(kind, len)`, `group = None`) or pass an explicit top-level parent.

### - [x] 674. Pasting a copied track can land between a group's header and its members, still in its old group (#545's fix doesn't cover paste) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:02 UTC, on top of commit `47a8ab33`. `insert_track`'s placement became `App::place_after` (after a group's whole block, in the picked track's group); a pasted track (`Clipboard::Track`) and a template track dropped from the browser use it and take that group, instead of going in at the picked index + 1 with their old group.
- **To verify:** `app::app_tests::a_pasted_track_lands_beside_a_picked_group`: a track copied from group G1, pasted with group G2's header picked, lands after G2's member and in no group. The builder saw it fail with the old placement (it landed between G2's header and its member).

`src/app.rs:4647`: `Clipboard::Track` is inserted at the selected index + 1 and keeps the copied track's `group`; `add_item`'s TemplateTrack branch (line 3350, `ti + 1`) places it the same way. `insert_track` avoids this (#545). Example: copy a track from group G, select another group's header and paste: the copy sits between that header and its members while still belonging to G; folding G hides a track far from G, and `duplicate_track` on the group inserts in the wrong place.

**Fix:** Work out the position as `insert_track` does (after the whole group block) and set `t.group` to the parent at that position.

### - [x] 675. Stop All Clips, a mapped Stop All and an empty grid pad keep a session slot recording (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:07 UTC, on top of commit `29f783f8`. A new `App::stop_all_clips` finishes every slot take (`finish_slot_take`) before stopping every clip; the Session's Stop All Clips button, a mapped Stop All and the assistant's `launch` stop_all use it, and an empty pad on a pad grid stops its track through `stop_track_or_group` (which finishes the take too).
- **To verify:** `app::app_tests::stop_all_finishes_a_slot_recording`: with a slot recording, Stop All Clips and a mapped Stop All each end it. The builder saw it fail without the finishing. (The grid pad's path goes through `stop_track_or_group`, already finishing takes.)

`src/session.rs:581`: `engine.stop_all_clips()` doesn't touch `slot_rec`; the mapped StopAll (app.rs:5701) and an empty pad on a pad grid (app.rs:5928, `engine.stop_track`) also skip `finish_slot_take`, which `stop_track_or_group` does call. Example: record into an armed audio track's empty slot and press Stop All Clips: playback stops but the input keeps recording into the slot until the transport stops.

**Fix:** Route these through a helper that finishes every key in `slot_rec` (or the track's own) before stopping.

### - [x] 676. Two held notes of the same pitch on different channels or ports record as one (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:11 UTC, on top of commit `397456bb`. `rec_notes` (the notes being recorded) is kept by the live note's own id, given at its note-on in `live_key` and carried by its note-off, with the pitch beside it; a note-off with no live note (id 0) finds an entry of its pitch, as before.
- **To verify:** `app::app_tests::two_held_notes_of_one_pitch_record_as_two`: C4 held on channel 2 from beat 4 and on channel 3 from beat 5, let go at 6 and 8: two notes are recorded, (4, 2 beats) and (5, 3 beats). The builder saw it fail keyed by pitch (one note, 5 for 1 beat).

`src/app.rs:3725`: Notes being recorded are kept in `rec_notes`, keyed by pitch only, while live notes are keyed by (port, channel, pitch). Example: with an MPE controller, hold C4 on channel 2, then C4 on channel 3; the second note-on overwrites the first's start, the first note-off records one note with the wrong start and length, and the second is never recorded.

**Fix:** Key `rec_notes` by the live note's full key (or its id) and pass that from `live_key`.

### - [x] 677. A note held when MIDI Map mode is switched on keeps sounding (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:16 UTC, on top of commit `25eb9ec9`. Switching MIDI Map mode on lets go of every live note held then (a new `App::release_live_notes`: each note's note-off to where its note-on went), so the mode can keep taking the keys' own messages. The control bar's MIDI and Key buttons and their right-click menu now switch the modes through `toggle_map_mode`, as the commands do, so every way in does this.
- **To verify:** `app::app_tests::midi_map_mode_lets_go_of_held_notes`: a key held on a track, then MIDI Map mode switched on: the note's note-off reaches the track. The builder saw it fail without the release (nothing sent).

`src/app.rs:6147`: In MIDI Map mode `handle_midi` hits `continue` for every channel message, NoteOff included, so the note-off never reaches `live_key`; `midi_held` is cleared but the engine never gets the off. Example: hold a key, switch MIDI Map mode on, let go: the instrument keeps playing until the mode is off and the key is played again.

**Fix:** In MIDI Map mode still pass NoteOff (and CC 120/123) to `live_key`/`live_midi` before the `continue`, or release every live note when the mode is switched on.

### - [x] 678. Capture MIDI mixes two clocks, so a note held across Play or Stop gets a wrong length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:20 UTC, on top of commit `3f0f48d5`. `capture_buf` keeps a steady stamp (`idle_clock`) beside each key's place stamp (the engine's beat while playing). `capture_midi` measures lengths, gaps and order on the steady stamps and uses the first note's place stamp only to place the phrase in its bar.
- **To verify:** `app::app_tests::capture_measures_a_note_held_across_play_or_stop`: a key pressed while playing (beat 100) and let go after Stop one steady beat later, and the other way round (pressed stopped, let go playing), each give a one-beat note in a one-bar clip. The builder saw it fail with lengths from the place stamps (0.05 beats).

`src/app.rs:3711`: Each keyboard event is stamped with the engine's beat clock while playing, otherwise with `idle_clock()` (beats since start), and `capture_midi` subtracts across them. Example: press a key while playing (engine clock about 100), stop, release: the off is stamped thousands of beats later, and Capture MIDI makes a note and clip thousands of beats long; the other way round the note gets the 0.05-beat minimum.

**Fix:** Stamp `capture_buf` with one steady clock (e.g. `idle_clock`), or close open notes and start a new phrase when the transport changes.

### - [x] 679. The Clip View's envelope target carries over to a clip on another track (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 17:38 UTC, on top of commit 063c1f72. The Clip View's Envelopes tab sends the chosen control back to Clip Volume when this clip can't have it: a device not on the clip's track, Transposition or Sample Offset on a MIDI clip, a send that isn't there
- **To verify:** detail::envelope_drag_tests::the_envelope_target_stays_with_its_track (fails without the fix: track A's Saturator stays the target on track B's clip)

`src/detail.rs:1098`: `clip_env_target` is one App-wide value that `clip_view` never resets (it resets only the pr_* state). Example: on track 1's clip pick Saturator: Drive, then select a clip on track 2: the chooser reads 'Mixer', but clicking adds an envelope aimed at track 1's Saturator to track 2's clip, which drives nothing; a Transpose or Sample Offset target carries from audio to MIDI clips the same way.

**Fix:** When the editor's clip changes, reset `clip_env_target` to Volume if its device isn't on the new clip's track or the target doesn't apply to the clip's kind.

### - [x] 680. Collect All and Save takes two different samples with the same name and size as one (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:24 UTC, on top of commit `a9d7a776`. Collect All and Save reuses a file of the same name in Samples/Collected only when it holds the same bytes (a new `files::same_contents`: sizes first, then the contents a piece at a time); otherwise the copy gets a new name (`Kick 2.wav`).
- **To verify:** `app::app_tests::collect_keeps_different_samples_of_one_name_and_size_apart`: two different `Kick.wav` files of one size from two folders, collected in one run, end up as two copies, each with its own bytes. The builder saw it fail comparing sizes only (both pointed at one copy).

`src/app.rs:4508`: An existing file in Samples/Collected with the same name and byte size is taken as the sample to collect, and the Set is pointed at it without copying. Example: two different 1-second 16-bit 44.1 kHz `Kick.wav` files from different packs, the second collected in a later run: its track now plays the first kick, without a word.

**Fix:** Compare contents (a hash, or a byte compare when sizes match) before reusing, and pick a new name otherwise.

### - [x] 681. The Solo button in an Arrangement track header isn't exclusive like the mixer's (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 17:33 UTC, on top of commit d4b3facf, with #668. A Solo press in an Arrangement track header clears the other tracks' and returns' solos unless Ctrl is held (a sweep on from the press adds the tracks it passes)
- **To verify:** arrange::arr_edit_tests::header_solo_is_exclusive_and_the_take_lanes_button_works (fails without the fix: track A and the return stay soloed)

`src/arrange.rs:2626`: It only toggles this track (`nt.solo = on`), while the mixer strip's Solo and the S key (`solo_selected`) clear the other solos unless Ctrl is held. Example: track 1 soloed, click S in track 2's header: both stay soloed.

**Fix:** When soloing without Ctrl, clear the other tracks' and returns' solos, as `solo_selected` does.

### - [x] 682. The mixer's exclusive Solo leaves return tracks soloed (#275 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 17:33 UTC, on top of commit d4b3facf, with #668. The mixer strip's exclusive Solo clears the returns' solos too
- **To verify:** session::mixer_solo_tests::the_mixers_solo_clears_the_returns_solos (fails without the fix: the return stays soloed)

`src/session.rs:2366`: It clears `solo` only on `song.tracks`; `solo_selected` clears the returns too. Example: Return A soloed, click Solo on track 1's strip: Return A stays soloed.

**Fix:** Clear over `tracks.iter_mut().chain(returns.iter_mut())`.

### - [x] 683. Favorites lists only items that are also in 'All', and matches them by name alone (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)
- **Fixed:** 2026-12-20 13:31 UTC, on top of commit `5cb9aad5`. Favorites are kept by identity (`browser::fav_key`: a file by its path, a plug-in by its id, a built-in instrument, drum kit or effect by its preset or kind, anything else by its type and name); a favorite kept by name before still counts. The Favorites list takes them from Drums, Sounds, Instruments, Plug-Ins and All (the specific lists first), and builds the rows of favorite files - samples, kits, Sets, presets, grooves, tunings in any folder - from their paths (`file_row`).
- **To verify:** `browser::tag_and_key_tests::favorites_are_kept_by_identity_from_every_list`: a drum kit from Drums and a sample in a folder of one's own, both made favorites, are listed under Favorites, and a sample of the same name elsewhere isn't marked. The builder saw it fail with the old by-name keeping and 'All'-only list (the sample missing).

`src/browser.rs:873`: `rows_for("Favorites")` filters `rows_for("All")`, which has no Core Library or Places samples, .ackit kits, plug-ins, User Library presets and Sets, tunings, grooves or template tracks; and matching by display name marks every row of that name. Example: in Drums, Add to Favorites on '808 Kick': the row gets its red dot, but Collections > Favorites still says to right-click something; a CLAP plug-in behaves the same.

**Fix:** Store favorites by identity (file path, plug-in id or preset index) and build the Favorites rows from every source.

### - [x] 684. With file extensions hidden, Favorites cuts sample names that contain dots (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)
- **Fixed:** 2026-12-20 17:45 UTC, on top of commit 784b6b07. The browser's own-tags and shown-name pass (now App::own_tags_and_name) runs once per row: Favorites' rows from the other lists, already through it, aren't cut again; its rows built from paths get it once
- **To verify:** browser::tag_and_key_tests::favorites_keep_names_with_dots (fails without the fix: 'Snare 1.5.wav' shows as 'Snare 1')

`src/browser.rs:874`: Favorites reuses `rows_for("All")`, which has already replaced each name with its stem, then strips again from the last dot (line 980). Example: 'Snare 1.5.wav', stored as 'Snare 1.5', shows as 'Snare 1', loses its red dot, offers Add instead of Remove, and its tags are looked up under 'Snare 1'.

**Fix:** Build Favorites from the rows before the stem and tag pass, or run that pass only once at the top-level call.

### - [x] 685. Middle-button panning barely works while the Console or Second Window is open (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)
- **Fixed:** 2026-12-20 13:36 UTC, on top of commit `dc2ed7f2`. The middle button's state (`widgets::MIDDLE`) is kept per window (`ViewportId`): `take_middle_button` files a pass's input under its `raw.viewport_id`, and `middle_drag` and `middle_origin` (now given the context) read the state of the window drawing.
- **To verify:** `widgets::middle_tests::another_windows_pass_leaves_the_pan_alone`: a main-window press and move, then another window's pass with its own pointer: the main window's pan this frame and its drag origin are as they were. The builder saw it fail with one state for all windows. (A try-out with the Console open is still worth doing.)

`src/widgets.rs:54`: Middle-drag state is one process-wide static reset on every viewport pass; the Console and Second Window are immediate viewports drawn before the main panels (app.rs:7451-7452), so their pass zeroes `delta` before the browser, Arrangement, Session and editors read it, and their pointer positions overwrite `last` and `origin`. Example: open View > Console and middle-drag in the Arrangement: the view barely moves or jumps.

**Fix:** Keep one state per ViewportId, or ignore input that isn't for the root viewport.

### - [x] 686. A tag you added can't be removed after Show File Extensions is switched (#625's fix covers only showing it) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)
- **Fixed:** 2026-12-20 17:45 UTC, on top of commit 784b6b07, with #684. The Tags row gathers your own tags under both forms of a sample's name (with and without the extension, tag_keys) and Remove Tag takes the tag off both
- **To verify:** browser::tag_and_key_tests::a_tag_added_either_way_can_be_removed (fails without the fix: a tag added as kick.wav shows on 'kick' with no Remove Tag menu)

`src/browser.rs:1238`: Rows show tags kept under both the full name and the stem (#625), but the Tags row looks up only `user_tags[sel_name]` for your own chips, and Remove Tag edits only that key. Example: add 'Punchy' to kick.wav with extensions shown, then hide extensions: 'kick' still shows Punchy, drawn as a built-in tag with no menu, so it can't be removed.

**Fix:** Gather `mine` from both keys and remove the tag from both.

### - [x] 694. The Arrangement automation chooser and MIDI mapping reach the wrong control on a plug-in with more than 256 controls (#364's fix doesn't cover them) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)
- **Fixed:** 2026-12-20 13:41 UTC, on top of commit `37b9782d`. The Arrangement's automation chooser lists a device's controls through `detail::mappable_controls` (a new module-level `device_auto_choices`, racks' chains too); `param_cell` (every device's control cell) offers a MIDI/key mapping spot and looks up modulation only for controls a one-byte number can hold (the first 256).
- **To verify:** `arrange::auto_choice_tests::automation_offers_only_the_controls_a_lane_can_keep`: a stand-in plug-in with 300 controls offers 256 choices, each once, the last being control 256. The builder saw it fail listing every control (300). The control cell's map spot past 256 needs a try-out with such a plug-in in MIDI Map mode.

`src/arrange.rs:2001`: `add_dev` lists every control of a device as `AutoTarget::Device { dev: d.uid, param: pi as u8 }` with no cap at 256, and `param_cell` (src/grainview.rs:72, the control cell of every device) maps with `MapTarget::DeviceParam(d.uid, i as u8)`; the modulation display there (lines 118, 120) casts the same way. `Device::info` holds a hosted plug-in's full parameter list. #364 put `detail::mappable_controls` into the Device View's modulator and envelope menus and a check into MCP, but not here. Example: on a plug-in with 300 controls, choosing control 300 in an Arrangement automation lane's chooser automates control 44; MIDI-mapping control 300 maps control 44.

**Fix:** List controls through `detail::mappable_controls` in `add_dev`, and skip the map spot (and the modulation lookup) in `param_cell` for `i > 255`.

### - [x] 695. Show Similar Files still leaves out the second and later Places (#639's fix keeps only the own folder and the first Place) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)
- **Fixed:** 2026-12-20 13:46 UTC, on top of commit `47add09a`. `similar_candidates` keeps the sample's own folder first, then takes the Places and the core library in turn, one sample from each round and round, up to the cap, so each gets its share; the #639 test now expects the turns.
- **To verify:** `browser::tag_filter_tests::similar_files_share_the_cap_among_the_places`: an own folder of 100, two Places of 5,000 each and a core library of 500: both Places get more than 1,500 of the 5,000 and the core library all 500. The builder saw it fail with the old order (the second Place got none).

`src/browser.rs:2103`: `similar_candidates` keeps the sample's own folder, then fills from each Place in turn, then the core library, up to `SIMILAR_MAX` (5,000). `scan_dir` returns up to about 4,000 items (src/library.rs:920), so the own folder and the first Place usually fill the cap, and the second and later Places, often the core library too, are never compared. The test `similar_files_keep_the_samples_own_folder_and_places` checks only the own folder and the first Place. Example: Places D:\Drums and E:\Loops, each over 2,500 samples, and the chosen sample in D:\Drums: no sample from E:\Loops is ever offered.

**Fix:** Give each Place (and the core library) a fair share of the cap after the own folder, e.g. round-robin, and extend the test to two Places past the cap.

### - [x] 696. The browser's sub-tag chips search every sub-tag for each main tag, every frame (#168's fix doesn't cover them) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)
- **Fixed:** 2026-12-20 17:49 UTC, on top of commit 06c5b329. The tag panel groups the finer tags under their main tags once per frame (kids_by_main, a map by main tag) instead of searching every finer tag for each main tag with a string built per pair
- **To verify:** browser::tag_and_key_tests::finer_tags_are_grouped_once (counts memory asked for: 601,301 pieces for 300 tags and 1,000 finer tags with the old search, under 20,000 now; and the same chips)

`src/browser.rs:1370`: For each main tag the chip row filters all sub-tags with `s.starts_with(&format!("{t}{sub_sep}"))`, building a string per sub-tag check: tags x sub-tags per group, every frame. Example: a library with 2,000 main tags and 5,000 'A › B' sub-tags does about 10 million compares and string builds a frame in the tag panel.

**Fix:** Group the sub-tags by their main tag once (a map from main tag to kids) before the loop.

### - [x] 698. A sound card input plugged in later shows in Settings only after Rescan, not when Settings is reopened (#167's fix) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)
- **Fixed:** 2026-12-20 17:54 UTC, on top of commit 332b1b2e. Closing Settings empties the kept list of sound card inputs, so it is listed afresh when Settings opens again (and still once while it shows)
- **To verify:** dialogs::lock_free_tests::the_audio_page_lists_the_inputs_once (fails without the fix: reopened Settings doesn't list the inputs again)

`src/dialogs.rs:362`: Since #167 the inputs are listed once into `self.inputs` and listed again only by the rescan button (line 354); closing Settings never empties the list, though #167's fix said to list them when the page opens. Example: open Settings > Audio, close it, plug in a USB microphone and reopen Settings: the microphone isn't offered until Rescan is pressed.

**Fix:** Empty `self.inputs` when Settings closes (or when the Audio page is opened).

### - [x] 168. The browser does work that grows with the square of the list, every frame (Medium)

- **Status:** Fixed in part, see #696
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-08 13:49 UTC, on top of commit `394002a`. `display_order` finds each parent's children in one pass; the filter chips' checks use the picks split by group once (`picked_by_group`, `row_passes`).
- **Fixed:** 2026-12-16 UTC, commit `e696ee6`. The groups' tag lists still searched the list for every row: now a set of tags seen (`browser::group_tags`); the once-a-frame chip lookup is `browser::live_tags`.
- **To verify:** proposed proof (the 2026-12-16 part by the builder who made it): `a_long_list_is_ordered_quickly`, and `many_tags_on_many_rows_stay_quick` (about 20 ms; 370 ms with the search put back, against a 300 ms limit). The checkup of 2026-12-17 found this proof weak (#697: the limit is too close) and a part not covered (#696: the sub-tag chips). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).
- **Checked:** 2026-12-18 UTC, the proof checkup (a separate review): the proof test passes, and fails with its fix taken out; the fix is in part only, the rest is #696, and the test's time limit is too close to tell (#697).

`src/browser.rs` (`display_order`) scanned every row for each top-level row, and with filters shown `would_show` and `pass` scanned every row per tag chip, building strings. A folder of 20,000 WAVs is about 4e8 steps a frame: the window freezes.

**Fix:** group children by parent in one pass, and work out the tag sets once per list.

### - [x] 639. Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix) (Medium)

- **Status:** Fixed in part, see #695
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)
- **Fixed:** 2026-12-16 UTC, commit `fbbda96`. `browser::similar_candidates` keeps the chosen sample's own folder first, then the Places, then the core library, each once, up to the cap.
- **To verify:** proposed proof, by the builder who made the fix: `similar_files_keep_the_samples_own_folder_and_places`. The checkup of 2026-12-17 found the fix incomplete: the Places fill one after another, so the second and later ones are still left out (#695). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).
- **Checked:** 2026-12-18 UTC, the proof checkup (a separate review): the proof test passes, and fails with its fix taken out; the fix is in part only, the rest is #695.

`src/browser.rs`: `start_similar` collected the core library's and every Place's samples, sorted them by path and cut them to `SIMILAR_MAX` (5,000) with `truncate`, so every path that sorts late was dropped whatever its sound, even those in the chosen sample's own folder.

**Fix:** put the target's own folder and the Places first, or take a fair share from each source, instead of an alphabetical `truncate`.

### - [x] 721. Group to Drum Kit, replacing an instrument and hot-swap leave automation, clip envelopes and modulators aimed at the removed device (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:58 UTC, commit `156ab2cb` (medium review of part 6a, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 13:53 UTC, on top of commit `4c906a49`. Group to Drum Kit, `place_device`'s instrument replacement and hot-swap each run `device_uids_deep` + `forget_devices` on the device they remove or replace, so its lanes, clip envelopes and modulator targets go with it; Group to Drum Kit says the device's own settings and automation stay behind. (Also: #671's refusal no longer makes an empty undo step.)
- **To verify:** `app::app_tests::a_replaced_device_takes_its_automation_with_it`: a sampler with an automation lane replaced by a dropped synth, then that synth hot-swapped: each old device's lane is gone. The builder saw each case fail without its call. (Group to Drum Kit's part runs in the device panel: by reading, and a try-out.)

`src/detail.rs:222`: Delete calls `forget_devices`, but Group to Drum Kit (case 4, `t.devices.remove(di)`), `place_device`'s instrument replacement (`tr.devices.retain(..)`, app.rs:3232) and hot-swap (`t.devices[i] = d` with a new uid, app.rs:3169) don't. Group to Drum Kit also drops the sampler's settings (tuning, envelope, filter) and keeps only the sample. Example: automate a Sampler's filter, then Group to Drum Kit or drop a new instrument over it: the old lane stays, aimed at a missing device, can't be cleared through the device, and is saved in the Set.

**Fix:** Run `device_uids_deep` + `forget_devices` on the removed or replaced devices in all three places, and carry the sampler's settings into the pad (or say they are lost).

### - [x] 722. A library MIDI clip dropped on a filled slot replaces its clip without a word, and ignores the row it was dropped on (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:58 UTC, commit `156ab2cb` (medium review of part 6a, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 13:58 UTC, on top of commit `acd22a57`. A new `App::slot_for_drop` picks the slot for a dropped library clip and a dropped sample alike: the row dropped on (a slot or a row of the new-track space) when it exists and is empty, else the next empty slot after it, else any empty one, else a new scene; a filled slot is never written over, and the window says where the clip went.
- **To verify:** `app::app_tests::a_dropped_clip_keeps_a_filled_slot_and_the_row`: a library clip dropped on a slot with a recorded clip leaves it there and goes into the next slot; dropped on row 3 of the new-track space it lands in row 3. The builder saw it fail writing over the slot.

`src/app.rs:3419`: `want` comes from `DropTarget::Slot(_, s)` with no check against the scene count (the sample branch has one), and line 3425 writes `slots[slot] = Some(clip)` whatever is there; the sample path also overwrites (line 3545). `DropTarget::NewTrackRow(s)` is ignored for MIDI clips, which go to the first empty slot. Example: drag a library clip onto a slot holding a recorded MIDI clip: the recording is gone; drop one on empty row 3 of the new-track area: it lands in row 1.

**Fix:** Check `want` against the scenes as the sample branch does, honour `NewTrackRow`, and refuse (or use the next empty slot) when the slot is filled.

### - [x] 723. Dragging several picked Arrangement clips moves only the grabbed clip's automation (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:58 UTC, commit `156ab2cb` (medium review of part 6a, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 14:16 UTC, on top of commit `73a1a4bd`. The automation points noted when a clip drag begins are kept with their track (`arr_move_auto`: track, lane, beat, value), and those under every clip picked with the dragged one are noted too; with Lock Envelopes off, each other track's noted points move with its clip by the same time, the grabbed clip's track as before.
- **To verify:** `arrange::clip_drag_view_tests::picked_clips_dragged_together_take_their_automation`: clips on two tracks picked together, each over a volume point, dragged right: both points move with their clips by the same time. The builder saw it fail with the other tracks' move off (the second track's point stayed).

`src/arrange.rs:939`: The group clips' `a.start += d` (line 904) never calls `move_clip_automation` for their tracks, while the grabbed clip's track does (line 943). Example: Ctrl-pick clips on tracks A and B, both with volume automation under them, drag one bar right with Lock Envelopes off: A's automation moves, B's stays behind.

**Fix:** With Lock Envelopes off, call `move_clip_automation` for every track in the group by the same `d`.

### - [x] 724. Capture Scene copies a frozen track's clip into the new row,, and Unfreeze loses it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:58 UTC, commit `156ab2cb` (medium review of part 6a, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 14:07 UTC, on top of commit `30be5dc2`. `capture_scene` keeps the row each clip plays in; for a frozen track it writes the kept original's clip of that row (a copy with its own id) into the original's new row too, so Unfreeze brings the captured row back; the track's own row gets its render as before.
- **To verify:** `app::app_tests::a_captured_frozen_tracks_clip_survives_unfreeze`: a frozen track playing its render, Capture Scene, Unfreeze: the new row holds the track's original clip. The builder saw it fail without writing into the kept original (the row came back empty).

`src/app.rs:2423`: `capture_scene` writes `self.song.tracks[t].slots[at] = c` for every track, frozen ones included, while paste and `move_session_clip` refuse frozen tracks; `unfreeze_track` puts back `orig.slots`, whose new row is empty. Example: play a clip on a frozen track, Capture Scene: the new scene shows it; Unfreeze: that row is empty on the track.

**Fix:** Skip frozen and group tracks when filling the captured row, or write the clip into the kept original's row too.

### - [x] 725. The Groove Pool's '1/8T' Base sets a 1/16-triplet grid (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 14:02 UTC, on top of commit `f075396e`. The Groove Pool's Base choices are a named table, `dialogs::GROOVE_BASES`, with 1/8T as a third of a beat (as on the note grids) and 1/16T (a sixth) added.
- **To verify:** `dialogs::groove_base_tests::groove_bases_match_the_note_grids`: every Base means the same beats as the note grid of the same name (`clippanel::GRIDS`). The builder saw it fail with 1/8T at a sixth of a beat.

`src/dialogs.rs:1006`: The `bases` table pairs `1.0 / 6.0` with "1/8T", while everywhere else (clippanel GRIDS, controlbar, fx SYNC_BEATS, prefs) 1/8T is 1/3 beat and 1/6 is 1/16T; a groove whose base really is 1/3 matches no entry and shows as "1/16". Example: Base = 1/8T gives pg.base = 0.1667, so the groove is applied on the wrong grid.

**Fix:** Make the entry `(1.0 / 3.0, "1/8T")`, and add `(1.0 / 6.0, "1/16T")` if that base should stay.

### - [ ] 726. The rack view edits chains and devices by position, so a chain inserted or removed in the same pass edits the wrong device or panics (#530/#626 again, in racks) (Medium)

- **Status:** Open
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#530 and #626 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/rackview.rs:481`: Calls like `nd.chains[ci].devices[di].on`, `nd.chains[ci].devices.remove(di)`, `nd.chains[ci].devices[di].params` (line 558) and `nd.chains[ci].mute/solo/vol_db/pan` (145-178) use positions read from the drawn device `d`. Duplicate Chain (`nd.chains.insert(ci+1)`) and `drop_chain`/`remove_chain` run in the same pass before the device section indexes `nd.chains[ci]` with `ci = d.sel_chain`. The kit view fixed this for pads and returns by looking up uids (#530, #626). Example: a chain before the selected one is deleted (or an assistant edit moves the chains) in the same pass as a click on a device's on-dot or knob: out of bounds (panic), or a device in another chain changes.

**Fix:** Look up chains and devices in `nd` by uid as kitview does, or stop drawing the device section after a chain was inserted or removed.

### - [x] 727. The fix for the window going black after a plug-in editor opens or closes works only on Windows (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:35 UTC, on top of commit `b0c4cf3e`. `GlKeep` saves and restores the current OpenGL context on every shipped system: WGL on Windows as before, EGL or GLX on Linux (looked up with `dlopen`/RTLD_NOLOAD only in libraries the program already loaded, so nothing is loaded and a system without one is fine), CGL on macOS; the save/restore logic is shared, behind a per-system `sys` module.
- **To verify:** `glkeep::tests::the_context_comes_back_after_a_switch` (a stand-in context switched to a plug-in's, or to none, is current again when the keep ends; seen failing with the restore off) and `glkeep::tests::every_shipped_system_keeps_the_context` (fails on any system whose `sys` module keeps nothing: before the fix, Linux and both Macs - checked by CI there). The real case is try-out 727 in docs/TRY-OUTS.md.

`src/glkeep.rs:32`: On Linux and both macOS builds `GlKeep` saves and restores nothing, though plug-in editors there use GLX/EGL or CGL/NSOpenGLContext on the same thread and can change the current context the same way. Example: on macOS or Linux, open and close a plug-in editor that draws with OpenGL: the thread's current context is the plug-in's or none, and AbleCraft's window draws black.

**Fix:** Add a GLX/EGL save and restore (glXGetCurrentContext/glXMakeCurrent, eglGetCurrentContext/eglMakeCurrent) and a CGL one (CGLGetCurrentContext/CGLSetCurrentContext), or make the eframe context current again after each plug-in editor call there; try it on each platform.

### - [x] 728. A drum pad's FX chips and + button run under its Send A/B boxes, and clicks go to the wrong control (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 18:14 UTC, on top of commit c5157a13. The drum pad panel's Send A and B boxes move off the effects row to the right of the knob row, one above the other, so the effect chips and + have the whole row and nothing lies under another control
- **To verify:** kitview::pad_fx_remove_tests::pad_effect_chips_stay_clear_of_the_sends (fails with the sends on the effects row: a long-named chip runs under Send A)

`src/kitview.rs:503`: The sends sit on the same row (`fx_y`) at pr.right()-96..pr.right()-4, but chips stop only when `cr.right() > pr.right() - 26`, and + follows the last chip. Example: a pad with two long-named effects: the chips run under Send A and + lands on Send B; clicking + starts a send drag.

**Fix:** Stop the chips (leaving room for +) before `pr.right() - 4 - 2*46`, or give the sends their own row.

### - [x] 729. The kit's Chain List drops the pads that don't fit, with no scrolling (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 18:14 UTC, on top of commit c5157a13, with #728. The kit's Chain List scrolls when more pads are filled than rows fit: the mouse wheel over it moves a row, arrows by its header page, and a pad picked on the grid comes into view
- **To verify:** kitview::pad_fx_remove_tests::the_chain_list_reaches_every_pad (fails without the fix: no way to reach the last pad)

`src/kitview.rs:281`: Rows are at least 14 pt and the loop `break`s once `y + row_h > list_bottom` (cr.bottom()-44), so lower pads can't be reached there and their choke group, volume, pan, mute and solo can't be edited. Example: a 16-pad kit in a device view about 220 pt high shows about 9 rows; pads 10-16 never show.

**Fix:** Put the rows in a ScrollArea, or add a '+N more' row with paging.

### - [x] 730. The control bar's position and loop fields can read one sixteenth early ('1.4.4' for '2.1.1') (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 18:01 UTC, on top of commit 7f3425d3. The control bar's position and loop fields take their bar, beat and sixteenth from widgets::bbs_parts (whole MIDI ticks, as every other display), through field_parts; typed edits start from those parts
- **To verify:** controlbar::typed_value_tests::the_fields_read_positions_as_the_other_displays_do (fails with the old floors: 3.9999999 beats read [1, 4, 5])

`src/controlbar.rs:148`: `bbs_field` works out bars, beats and sixteenths with its own floating-point floors (only the sixteenth gets a 1e-6 nudge); `widgets::bbs_parts`, which rounds to whole MIDI ticks first to fix exactly this, isn't used here, and typed or dragged edits start from these parts. Example: a position of 3.9999999 beats in 4/4 reads '1.4.4' where other displays read '2.1.1'; typing '2' in its bar part then gives 7.75 beats, not 4.

**Fix:** Take the parts from `crate::widgets::bbs_parts(beat, bl)` (adding 1 for positions).
