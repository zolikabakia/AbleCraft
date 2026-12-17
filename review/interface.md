# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(103).md`](../ISSUES(103).md).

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

### - [ ] 668. The take-lanes button in an Arrangement track header does nothing (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/arrange.rs:2714`: The click sets `nt.show_takes` and `changed`, but the write-back at lines 2763-2779 copies mute, solo, arm, volume, pan, sends, routing and monitor and never `show_takes`, so the change is lost and an empty undo step is made. Example: clicking the take-lanes button marks the Set modified but take lanes neither show nor hide; only the track menu or the shortcut works.

**Fix:** Add `d.show_takes = nt.show_takes;` to the write-back block.

### - [ ] 669. A sample or clip dropped on a frozen or group track goes in, and is lost at Unfreeze (#282's fix doesn't cover clips) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:7102`: `handle_drop` calls `add_item` on the drop zone under the pointer without checking `drop_ok`, which only lights the column, and `add_item` doesn't refuse frozen or group tracks for Sample or Clip items, unlike `move_session_clip` and `paste`. The same guard is missing in `clip_to_arrangement` (line 3018, Copy to Arrangement) and the Slot branch of `duplicate_selected` (line 2980). Example: a sample dropped on a frozen track goes into its slot; Unfreeze restores the original slots and the dropped clip is gone without a word; on a group it is never drawn.

**Fix:** Check `drop_ok(item, ti)` before `add_item` for track, slot and lane targets, and refuse frozen or group tracks in `add_item`, `clip_to_arrangement` and `duplicate_selected`'s Slot branch.

### - [ ] 670. Delete or Cut from an Arrangement clip's right-click menu also removes the Ctrl-picked clips (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/arrange.rs:807`: A left click on an unpicked clip clears `multi` (lines 723-726), but the right-click path doesn't, and `delete_selected` removes `sel.multi()` plus the focused clip. Example: Ctrl+click clips A and B, right-click clip C on another lane, choose Delete: A, B and C are deleted.

**Fix:** In the `secondary_clicked` branch, clear `sel.multi_mut()` when `(ti, ci)` is not already in it.

### - [ ] 671. Group to Drum Kit is offered for a Convolution Reverb and puts an instrument among audio effects (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/detail.rs:222`: The item is enabled for any device whose `sample` holds data, which includes the reverb's impulse response, and action `a == 4` swaps the device for a `drum_kit` instrument in place without checking chain order or track kind. Example: a Convolution Reverb with an IR on an audio track or a return, Group to Drum Kit: a drum kit now sits among the audio effects; on a MIDI track with a synth it is a second instrument after the effects.

**Fix:** Enable the item and run the action only for instruments (`d.is_instrument()`), or check the result with `can_move`/`put_device`.

### - [ ] 672. The Arm buttons work on frozen tracks, and what is recorded is lost at Unfreeze (#616's fix doesn't cover the buttons) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/session.rs:2380`: The mixer strip's Arm button and the Arrangement header's (arrange.rs:2641) are guarded only by `!t.is_group`, while `arm_selected` refuses frozen tracks and says their arm buttons aren't shown. Example: freeze a track, click its Arm button and record: takes go into the frozen track's arrangement or a slot, and Unfreeze restores the original clips, losing the recording.

**Fix:** Add `t.frozen.is_none()` to both arm-button conditions.

### - [ ] 673. A drop into the empty space for a new track puts the new track inside the last group (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:2745`: The drop selects the last track and calls `insert_track`, which gives the new track the selected track's `group`. The same pattern is in `place_device` (lines 3199, 3209) and the Sample branch of `add_item` (line 3496). Example: the Set's last tracks are inside group G; dragging a clip, sample or instrument right of the tracks makes a new member of G, routed into G and hidden when G is folded.

**Fix:** For NewTrack, NewTrackRow and NewTrackAt targets, append the track at the top level (`song.add_track(kind, len)`, `group = None`) or pass an explicit top-level parent.

### - [ ] 674. Pasting a copied track can land between a group's header and its members, still in its old group (#545's fix doesn't cover paste) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:4647`: `Clipboard::Track` is inserted at the selected index + 1 and keeps the copied track's `group`; `add_item`'s TemplateTrack branch (line 3350, `ti + 1`) places it the same way. `insert_track` avoids this (#545). Example: copy a track from group G, select another group's header and paste: the copy sits between that header and its members while still belonging to G; folding G hides a track far from G, and `duplicate_track` on the group inserts in the wrong place.

**Fix:** Work out the position as `insert_track` does (after the whole group block) and set `t.group` to the parent at that position.

### - [ ] 675. Stop All Clips, a mapped Stop All and an empty grid pad keep a session slot recording (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/session.rs:581`: `engine.stop_all_clips()` doesn't touch `slot_rec`; the mapped StopAll (app.rs:5701) and an empty pad on a pad grid (app.rs:5928, `engine.stop_track`) also skip `finish_slot_take`, which `stop_track_or_group` does call. Example: record into an armed audio track's empty slot and press Stop All Clips: playback stops but the input keeps recording into the slot until the transport stops.

**Fix:** Route these through a helper that finishes every key in `slot_rec` (or the track's own) before stopping.

### - [ ] 676. Two held notes of the same pitch on different channels or ports record as one (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:3725`: Notes being recorded are kept in `rec_notes`, keyed by pitch only, while live notes are keyed by (port, channel, pitch). Example: with an MPE controller, hold C4 on channel 2, then C4 on channel 3; the second note-on overwrites the first's start, the first note-off records one note with the wrong start and length, and the second is never recorded.

**Fix:** Key `rec_notes` by the live note's full key (or its id) and pass that from `live_key`.

### - [ ] 677. A note held when MIDI Map mode is switched on keeps sounding (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:6147`: In MIDI Map mode `handle_midi` hits `continue` for every channel message, NoteOff included, so the note-off never reaches `live_key`; `midi_held` is cleared but the engine never gets the off. Example: hold a key, switch MIDI Map mode on, let go: the instrument keeps playing until the mode is off and the key is played again.

**Fix:** In MIDI Map mode still pass NoteOff (and CC 120/123) to `live_key`/`live_midi` before the `continue`, or release every live note when the mode is switched on.

### - [ ] 678. Capture MIDI mixes two clocks, so a note held across Play or Stop gets a wrong length (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:3711`: Each keyboard event is stamped with the engine's beat clock while playing, otherwise with `idle_clock()` (beats since start), and `capture_midi` subtracts across them. Example: press a key while playing (engine clock about 100), stop, release: the off is stamped thousands of beats later, and Capture MIDI makes a note and clip thousands of beats long; the other way round the note gets the 0.05-beat minimum.

**Fix:** Stamp `capture_buf` with one steady clock (e.g. `idle_clock`), or close open notes and start a new phrase when the transport changes.

### - [ ] 679. The Clip View's envelope target carries over to a clip on another track (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/detail.rs:1098`: `clip_env_target` is one App-wide value that `clip_view` never resets (it resets only the pr_* state). Example: on track 1's clip pick Saturator: Drive, then select a clip on track 2: the chooser reads 'Mixer', but clicking adds an envelope aimed at track 1's Saturator to track 2's clip, which drives nothing; a Transpose or Sample Offset target carries from audio to MIDI clips the same way.

**Fix:** When the editor's clip changes, reset `clip_env_target` to Volume if its device isn't on the new clip's track or the target doesn't apply to the clip's kind.

### - [ ] 680. Collect All and Save takes two different samples with the same name and size as one (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/app.rs:4508`: An existing file in Samples/Collected with the same name and byte size is taken as the sample to collect, and the Set is pointed at it without copying. Example: two different 1-second 16-bit 44.1 kHz `Kick.wav` files from different packs, the second collected in a later run: its track now plays the first kick, without a word.

**Fix:** Compare contents (a hash, or a byte compare when sizes match) before reusing, and pick a new name otherwise.

### - [ ] 681. The Solo button in an Arrangement track header isn't exclusive like the mixer's (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/arrange.rs:2626`: It only toggles this track (`nt.solo = on`), while the mixer strip's Solo and the S key (`solo_selected`) clear the other solos unless Ctrl is held. Example: track 1 soloed, click S in track 2's header: both stay soloed.

**Fix:** When soloing without Ctrl, clear the other tracks' and returns' solos, as `solo_selected` does.

### - [ ] 682. The mixer's exclusive Solo leaves return tracks soloed (#275 again) (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6a, interface: main views)

`src/session.rs:2366`: It clears `solo` only on `song.tracks`; `solo_selected` clears the returns too. Example: Return A soloed, click Solo on track 1's strip: Return A stays soloed.

**Fix:** Clear over `tracks.iter_mut().chain(returns.iter_mut())`.

### - [ ] 683. Favorites lists only items that are also in 'All', and matches them by name alone (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)

`src/browser.rs:873`: `rows_for("Favorites")` filters `rows_for("All")`, which has no Core Library or Places samples, .ackit kits, plug-ins, User Library presets and Sets, tunings, grooves or template tracks; and matching by display name marks every row of that name. Example: in Drums, Add to Favorites on '808 Kick': the row gets its red dot, but Collections > Favorites still says to right-click something; a CLAP plug-in behaves the same.

**Fix:** Store favorites by identity (file path, plug-in id or preset index) and build the Favorites rows from every source.

### - [ ] 684. With file extensions hidden, Favorites cuts sample names that contain dots (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)

`src/browser.rs:874`: Favorites reuses `rows_for("All")`, which has already replaced each name with its stem, then strips again from the last dot (line 980). Example: 'Snare 1.5.wav', stored as 'Snare 1.5', shows as 'Snare 1', loses its red dot, offers Add instead of Remove, and its tags are looked up under 'Snare 1'.

**Fix:** Build Favorites from the rows before the stem and tag pass, or run that pass only once at the top-level call.

### - [ ] 685. Middle-button panning barely works while the Console or Second Window is open (Medium)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)

`src/widgets.rs:54`: Middle-drag state is one process-wide static reset on every viewport pass; the Console and Second Window are immediate viewports drawn before the main panels (app.rs:7451-7452), so their pass zeroes `delta` before the browser, Arrangement, Session and editors read it, and their pointer positions overwrite `last` and `origin`. Example: open View > Console and middle-drag in the Arrangement: the view barely moves or jumps.

**Fix:** Keep one state per ViewportId, or ignore input that isn't for the root viewport.

### - [ ] 686. A tag you added can't be removed after Show File Extensions is switched (#625's fix covers only showing it) (Low)

- **Status:** Open
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 6b, interface: panels and dialogs)

`src/browser.rs:1238`: Rows show tags kept under both the full name and the stem (#625), but the Tags row looks up only `user_tags[sel_name]` for your own chips, and Remove Tag edits only that key. Example: add 'Punchy' to kick.wav with extensions shown, then hide extensions: 'kick' still shows Punchy, drawn as a built-in tag with no menu, so it can't be removed.

**Fix:** Gather `mine` from both keys and remove the tag from both.

### - [ ] 694. The Arrangement automation chooser and MIDI mapping reach the wrong control on a plug-in with more than 256 controls (#364's fix doesn't cover them) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)

`src/arrange.rs:2001`: `add_dev` lists every control of a device as `AutoTarget::Device { dev: d.uid, param: pi as u8 }` with no cap at 256, and `param_cell` (src/grainview.rs:72, the control cell of every device) maps with `MapTarget::DeviceParam(d.uid, i as u8)`; the modulation display there (lines 118, 120) casts the same way. `Device::info` holds a hosted plug-in's full parameter list. #364 put `detail::mappable_controls` into the Device View's modulator and envelope menus and a check into MCP, but not here. Example: on a plug-in with 300 controls, choosing control 300 in an Arrangement automation lane's chooser automates control 44; MIDI-mapping control 300 maps control 44.

**Fix:** List controls through `detail::mappable_controls` in `add_dev`, and skip the map spot (and the modulation lookup) in `param_cell` for `i > 255`.

### - [ ] 695. Show Similar Files still leaves out the second and later Places (#639's fix keeps only the own folder and the first Place) (Medium)

- **Status:** Open
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)

`src/browser.rs:2103`: `similar_candidates` keeps the sample's own folder, then fills from each Place in turn, then the core library, up to `SIMILAR_MAX` (5,000). `scan_dir` returns up to about 4,000 items (src/library.rs:920), so the own folder and the first Place usually fill the cap, and the second and later Places, often the core library too, are never compared. The test `similar_files_keep_the_samples_own_folder_and_places` checks only the own folder and the first Place. Example: Places D:\Drums and E:\Loops, each over 2,500 samples, and the chosen sample in D:\Drums: no sample from E:\Loops is ever offered.

**Fix:** Give each Place (and the core library) a fair share of the cap after the own folder, e.g. round-robin, and extend the test to two Places past the cap.

### - [ ] 696. The browser's sub-tag chips search every sub-tag for each main tag, every frame (#168's fix doesn't cover them) (Low)

- **Status:** Open
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)

`src/browser.rs:1370`: For each main tag the chip row filters all sub-tags with `s.starts_with(&format!("{t}{sub_sep}"))`, building a string per sub-tag check: tags x sub-tags per group, every frame. Example: a library with 2,000 main tags and 5,000 'A › B' sub-tags does about 10 million compares and string builds a frame in the tag panel.

**Fix:** Group the sub-tags by their main tag once (a map from main tag to kids) before the loop.

### - [ ] 698. A sound card input plugged in later shows in Settings only after Rescan, not when Settings is reopened (#167's fix) (Low)

- **Status:** Open
- **Found:** 2026-12-17 23:00 UTC, commit `77b511c` (checkup of the builder's proofs since 2026-12-13)

`src/dialogs.rs:362`: Since #167 the inputs are listed once into `self.inputs` and listed again only by the rescan button (line 354); closing Settings never empties the list, though #167's fix said to list them when the page opens. Example: open Settings > Audio, close it, plug in a USB microphone and reopen Settings: the microphone isn't offered until Rescan is pressed.

**Fix:** Empty `self.inputs` when Settings closes (or when the Audio page is opened).

### - [x] 67. A very long note or clip freezes the editors (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present; a fourth place: the note editor's beat lines draw every bar of a zoomed-out long clip (second pass of part 6a)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821`. The envelope grid counts its lines, loop seams start at the first visible pass, E+click looks only near the click; lengths are limited as for #28.
- **Fixed:** 2026-12-17 UTC, commit `9b3f078`. The fourth place: the note editor's beat lines are counted (`detail::beat_lines`: bars doubled until lines are 4 px apart, at most 4,096); E+click's search moved into `detail::split_point`.
- **To verify:** proposed proof (the last two parts by the builder who made them; not yet checked by anyone else): the length limits by `huge_lengths_are_held_in_reach`, the envelope grid by `a_huge_clip_draws_a_bounded_envelope_grid` and the loop seams by `far_into_a_long_looped_clip_the_seams_are_bounded` (each failed with its bound taken out); E+click by `e_click_splits_at_the_nearest_line_even_on_a_huge_note` (the old full scan gave no answer in 5 s); the beat lines by `the_note_editors_beat_lines_are_bounded` (5,000,002 lines a frame before). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).

The same kind of loop as #28, in more places: E+click to split a note scans every grid step of the note's length; the clip envelope editor draws one grid line per beat over the clip length; arrangement loop seams draw one line per loop pass; and the note editor's beat lines draw one per bar. A note of 1e9 beats hangs E+click; near 1e16 the envelope loop never ends, because `b += 1.0` stops changing `b`.

**Fix:** search for the split only near the click, draw only visible grid lines with a cap, and start the seam loop at the first visible pass with a cap. With #28's limits on note and clip lengths, these become safe too.

### - [x] 168. The browser does work that grows with the square of the list, every frame (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-08 13:49 UTC, on top of commit `394002a`. `display_order` finds each parent's children in one pass; the filter chips' checks use the picks split by group once (`picked_by_group`, `row_passes`).
- **Fixed:** 2026-12-16 UTC, commit `e696ee6`. The groups' tag lists still searched the list for every row: now a set of tags seen (`browser::group_tags`); the once-a-frame chip lookup is `browser::live_tags`.
- **To verify:** proposed proof (the 2026-12-16 part by the builder who made it): `a_long_list_is_ordered_quickly`, and `many_tags_on_many_rows_stay_quick` (about 20 ms; 370 ms with the search put back, against a 300 ms limit). The checkup of 2026-12-17 found this proof weak (#697: the limit is too close) and a part not covered (#696: the sub-tag chips). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).

`src/browser.rs` (`display_order`) scanned every row for each top-level row, and with filters shown `would_show` and `pass` scanned every row per tag chip, building strings. A folder of 20,000 WAVs is about 4e8 steps a frame: the window freezes.

**Fix:** group children by parent in one pass, and work out the tag sets once per list.

### - [x] 448. The MPE tab builds a curve for every note with expression each frame, visible or not (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2)
- **Fixed:** 2026-12-07 16:11 UTC, on top of commit `4c07b09`. The MPE tab draws a note's pitch curve only when the note is in view (which, the tab spanning the whole clip, skipped nothing).
- **Fixed:** 2026-12-17 UTC, commit `5e4db88`. A curve is drawn only where it can show, at most one point per two points of width (`mpe::curve_steps`).
- **To verify:** proposed proof, by the builder who made the fix: `mpe::huge_clip_tests::tiny_mpe_notes_draw_no_curves_and_wide_ones_do` (5,000 tiny notes draw no curve points, 85,000 with the old drawing; a wide note keeps its 17). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).

`src/mpe.rs`: a 17-point Vec and line shape per note per frame, including notes outside the view, so a clip with thousands of MPE-recorded notes slows the window.

**Fix:** skip notes outside `top`, and reuse one point buffer.

### - [x] 639. Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)
- **Fixed:** 2026-12-16 UTC, commit `fbbda96`. `browser::similar_candidates` keeps the chosen sample's own folder first, then the Places, then the core library, each once, up to the cap.
- **To verify:** proposed proof, by the builder who made the fix: `similar_files_keep_the_samples_own_folder_and_places`. The checkup of 2026-12-17 found the fix incomplete: the Places fill one after another, so the second and later ones are still left out (#695). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).

`src/browser.rs`: `start_similar` collected the core library's and every Place's samples, sorted them by path and cut them to `SIMILAR_MAX` (5,000) with `truncate`, so every path that sorts late was dropped whatever its sound, even those in the chosen sample's own folder.

**Fix:** put the target's own folder and the Places first, or take a fair share from each source, instead of an alphabetical `truncate`.

### - [x] 640. Every Show Similar Files click starts a scan of up to 5,000 samples that can't be stopped (#76's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)
- **Fixed:** 2026-12-16 UTC, commit `fbbda96`. The search is a `browser::SimilarJob` that tells its thread to stop when it is let go (replaced or cleared); `library::similar_samples` reads no more files once told.
- **To verify:** proposed proof, by the builder who made the fix: `show_similar_files_looks_on_a_thread_of_its_own` (letting a job go sets its stop; a stopped search compares nothing). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).

`src/browser.rs`: `start_similar` spawned a thread that scans every Place and runs `similar_samples` over up to 5,000 files. Leaving the section, going back or clicking again only dropped the receiver; the thread still did all its work.

**Fix:** give the job a cancel flag, set when `browser_similar_job` is replaced or cleared and checked between files; or don't start a new job while one is running.