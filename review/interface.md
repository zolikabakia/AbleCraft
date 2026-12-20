# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(76).md`](../ISSUES(76).md).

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

### - [x] 671. Group to Drum Kit is offered for a Convolution Reverb and puts an instrument among audio effects (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 12:45 UTC, on top of commit `42164f54`. A new `detail::can_group_to_kit` (an instrument playing a sample) decides both whether Group to Drum Kit is offered in the device's menu and whether the action runs; otherwise it says why.
- **To verify:** `detail::group_kit_tests::only_a_sample_playing_instrument_groups_to_a_kit`: a One-Shot Sampler with a hit may become a kit; a Convolution Reverb with an impulse response, and a sampler with no sample, may not. The builder saw it fail with the old rule (any device holding a sample).

`src/detail.rs:222`: The item is enabled for any device whose `sample` holds data, which includes the reverb's impulse response, and action `a == 4` swaps the device for a `drum_kit` instrument in place without checking chain order or track kind. Example: a Convolution Reverb with an IR on an audio track or a return, Group to Drum Kit: a drum kit now sits among the audio effects; on a MIDI track with a synth it is a second instrument after the effects.

**Fix:** Enable the item and run the action only for instruments (`d.is_instrument()`), or check the result with `can_move`/`put_device`.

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

### - [x] 678. Capture MIDI mixes two clocks, so a note held across Play or Stop gets a wrong length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)
- **Fixed:** 2026-12-20 13:20 UTC, on top of commit `3f0f48d5`. `capture_buf` keeps a steady stamp (`idle_clock`) beside each key's place stamp (the engine's beat while playing). `capture_midi` measures lengths, gaps and order on the steady stamps and uses the first note's place stamp only to place the phrase in its bar.
- **To verify:** `app::app_tests::capture_measures_a_note_held_across_play_or_stop`: a key pressed while playing (beat 100) and let go after Stop one steady beat later, and the other way round (pressed stopped, let go playing), each give a one-beat note in a one-bar clip. The builder saw it fail with lengths from the place stamps (0.05 beats).

`src/app.rs:3711`: Each keyboard event is stamped with the engine's beat clock while playing, otherwise with `idle_clock()` (beats since start), and `capture_midi` subtracts across them. Example: press a key while playing (engine clock about 100), stop, release: the off is stamped thousands of beats later, and Capture MIDI makes a note and clip thousands of beats long; the other way round the note gets the 0.05-beat minimum.

**Fix:** Stamp `capture_buf` with one steady clock (e.g. `idle_clock`), or close open notes and start a new phrase when the transport changes.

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

### - [x] 696. The browser's sub-tag chips search every sub-tag for each main tag, every frame (#168's fix doesn't cover them) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)
- **Fixed:** 2026-12-20 17:49 UTC, on top of commit 06c5b329. The tag panel groups the finer tags under their main tags once per frame (kids_by_main, a map by main tag) instead of searching every finer tag for each main tag with a string built per pair
- **To verify:** browser::tag_and_key_tests::finer_tags_are_grouped_once (counts memory asked for: 601,301 pieces for 300 tags and 1,000 finer tags with the old search, under 20,000 now; and the same chips)

`src/browser.rs:1370`: For each main tag the chip row filters all sub-tags with `s.starts_with(&format!("{t}{sub_sep}"))`, building a string per sub-tag check: tags x sub-tags per group, every frame. Example: a library with 2,000 main tags and 5,000 'A › B' sub-tags does about 10 million compares and string builds a frame in the tag panel.

**Fix:** Group the sub-tags by their main tag once (a map from main tag to kids) before the loop.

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

### - [x] 730. The control bar's position and loop fields can read one sixteenth early ('1.4.4' for '2.1.1') (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 18:01 UTC, on top of commit 7f3425d3. The control bar's position and loop fields take their bar, beat and sixteenth from widgets::bbs_parts (whole MIDI ticks, as every other display), through field_parts; typed edits start from those parts
- **To verify:** controlbar::typed_value_tests::the_fields_read_positions_as_the_other_displays_do (fails with the old floors: 3.9999999 beats read [1, 4, 5])

`src/controlbar.rs:148`: `bbs_field` works out bars, beats and sixteenths with its own floating-point floors (only the sixteenth gets a 1e-6 nudge); `widgets::bbs_parts`, which rounds to whole MIDI ticks first to fix exactly this, isn't used here, and typed or dragged edits start from these parts. Example: a position of 3.9999999 beats in 4/4 reads '1.4.4' where other displays read '2.1.1'; typing '2' in its bar part then gives 7.75 beats, not 4.

**Fix:** Take the parts from `crate::widgets::bbs_parts(beat, bl)` (adding 1 for positions).
