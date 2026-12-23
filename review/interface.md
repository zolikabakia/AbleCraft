# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(105).md`](../ISSUES(105).md).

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

### - [ ] 727. The fix for the window going black after a plug-in editor opens or closes works only on Windows (Medium)

- **Status:** Fixed in part: the cycle 5 review (2026-12-22) found the GLX lookup cached as missing when AbleCraft runs on EGL (Wayland), so a plug-in's GLX context is never released there; see #837.
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:35 UTC, on top of commit `b0c4cf3e`. `GlKeep` saves and restores the current OpenGL context on every shipped system: WGL on Windows as before, EGL or GLX on Linux (looked up with `dlopen`/RTLD_NOLOAD only in libraries the program already loaded, so nothing is loaded and a system without one is fine), CGL on macOS; the save/restore logic is shared, behind a per-system `sys` module.
- **To verify:** `glkeep::tests::the_context_comes_back_after_a_switch` (a stand-in context switched to a plug-in's, or to none, is current again when the keep ends; seen failing with the restore off) and `glkeep::tests::every_shipped_system_keeps_the_context` (fails on any system whose `sys` module keeps nothing: before the fix, Linux and both Macs - checked by CI there). The real case is try-out 727 in docs/TRY-OUTS.md.
- **Fixed (the rest):** 2026-12-20 23:33 UTC, on top of commit 0d884904. GlKeep also remembers the other OpenGL API's state (on Linux the GLX context, display and drawables, beside the EGL context it keeps) and on drop makes AbleCraft's context current again when either changed: a plug-in making a GLX context current left EGL's as it was, so nothing was put back while GL calls went to GLX
- **To verify (the rest):** glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back (EGL unchanged, GLX switched by the editor: AbleCraft's context made current again; fails with Drop comparing only the context, as before). The real case on Linux stays for try-out 727.
- **Fixed (the rest):** 2026-12-21 21:49 UTC. Rewritten with #788: instead of saving 'whichever API has a context, EGL first' and comparing the other API's state, GlKeep keeps the API AbleCraft draws through (remembered at the first keep on the thread), restores only it, and lets go of a context a plug-in left current in the other API before making AbleCraft's current last - so a GLX editor beside AbleCraft's EGL, and an EGL editor beside AbleCraft's GLX, both give the window its context back
- **To verify (the rest):** glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back and glkeep::tests::a_plug_ins_egl_context_is_never_taken_for_ablecrafts_glx (test stand-ins for EGL and GLX, on every system); the real case is try-out 727 on Linux
- **Fixed (the rest):** 2026-12-22 14:21 UTC, with #837: the GLX and EGL lookups keep only a found library and look again while none is found, so GLX loaded by a plug-in after AbleCraft started on EGL (Wayland) is seen.
- **To verify (the rest):** glkeep::found_once_tests::a_failed_lookup_is_tried_again_and_a_found_one_kept (fails with the first lookup kept for good); the real case is try-out 727 on Linux (Wayland, a GLX plug-in editor such as Surge XT).

`src/glkeep.rs:32`: On Linux and both macOS builds `GlKeep` saves and restores nothing, though plug-in editors there use GLX/EGL or CGL/NSOpenGLContext on the same thread and can change the current context the same way. Example: on macOS or Linux, open and close a plug-in editor that draws with OpenGL: the thread's current context is the plug-in's or none, and AbleCraft's window draws black.

**Fix:** Add a GLX/EGL save and restore (glXGetCurrentContext/glXMakeCurrent, eglGetCurrentContext/eglMakeCurrent) and a CGL one (CGLGetCurrentContext/CGLSetCurrentContext), or make the eframe context current again after each plug-in editor call there; try it on each platform.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the shared save/restore logic is proven on Windows (`GlKeep::drop` without `make_current` fails `the_context_comes_back_after_a_switch`); the new EGL/GLX/CGL code runs only on Linux and macOS, where `every_shipped_system_keeps_the_context` passes in CI, but no check has shown it failing without the fix. Stays for try-out 727.
- **Re-checked 2026-12-21 00:20 UTC (medium review of part 6b, cycle 2, `5cddfc23`):** not fully fixed. On Linux, `glkeep::current()` checks EGL first and returns as soon as EGL has a context; EGL keeps its own current context when a plug-in makes a GLX context current, so after the call `current()` still equals the saved EGL state and `Drop` skips `make_current`, while libglvnd sends GL calls to the API made current last (GLX). With eframe on EGL (its default on Wayland and X11) and a JUCE or VSTGUI editor drawing with GLX, the window still goes black: the #727 symptom. Fix: save both the EGL and GLX states and, on drop, restore AbleCraft's API whenever either differs (or always make the saved API current). Status: fixed in part.
- **Checked:** 2026-12-21 02:55 UTC, a separate validation at `62029a3b`: the restore logic is proven on Windows through the test stand-ins: `glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back` fails with `Drop` comparing only the context, not the GLX one beside it. The two tests named in To verify still pass with that change, so they don't prove #727. The real GLX query (`sys::other()`) runs only on Linux and was not exercised: it stays not verified until a Linux try-out (727 in docs/TRY-OUTS.md) shows a GLX plug-in editor opening and closing without the window going black.
- **Re-checked:** 2026-12-21 05:05 UTC, cycle 3 review: the fix may not work where it is meant to. With AbleCraft on EGL and the plug-in on GLX, the restore only calls eglMakeCurrent with the EGL context already current, and the plug-in's GLX context stays current; with libglvnd that can short-circuit, so GL keeps going to the GLX vendor and the window stays black. The next GlKeep also takes the plug-in's GLX state as its baseline in `other`. Rest of the fix: release GLX first (glXMakeContextCurrent(dpy, 0, 0, NULL)), or make EGL not current and then current again, and check it on a Mesa/glvnd system. The mirror case is #788.
- **Held back:** 2026-12-21 UTC. Its fix is in question and needs a Linux system to prove, so it is left out of the next fix run with #788; the person decides when it goes back to the builder.
- **Checked 2026-12-22 00:20 UTC (fix run 4 validation, `499a0998`): the logic is proven, not moved.** `glkeep::tests::a_plug_ins_egl_context_is_never_taken_for_ablecrafts_glx` fails when the API is picked afresh at every keep, and when the plug-in's context is not let go of. But `state`, `make_current` and `release` are test stand-ins, and the Linux calls (eglMakeCurrent, glXMakeContextCurrent) never run: try-out 727 on Linux is still needed.

### - [x] 788. On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 05:05 UTC, commit `b6e3bc7c` (Cycle 3 medium review, part 6b)
- **Fixed:** 2026-12-21 21:49 UTC. On top of commit c5c21b49. The cause (in #727's fix): GlKeep found 'AbleCraft's context' anew at every keep, looking at EGL first, so on Linux with AbleCraft on GLX a plug-in's EGL context left current was taken for AbleCraft's, saved and made current again. Now GlKeep remembers the API AbleCraft draws through on the thread (OURS: the one current at the first keep, before any plug-in call) and always saves and restores that API; on the way back, a context the call left current in the other API is let go of (eglMakeCurrent / glXMakeContextCurrent with no surface and no context) before AbleCraft's is made current last. Written with test stand-ins; the real case needs a Linux try-out (try-out 727)
- **To verify:** glkeep::tests::a_plug_ins_egl_context_is_never_taken_for_ablecrafts_glx (AbleCraft on GLX, a plug-in making an EGL context current, then a later keep with it current again: fails without the fix, the plug-in's EGL context saved as AbleCraft's); the real case is try-out 727 on Linux

`src/glkeep.rs:213`: `sys::current()` always checks EGL first. After the restore puts GLX back, the plug-in's EGL context stays current, so the next `GlKeep::new()` saves (EGL, plug-in context) as "ours" and its Drop makes the plug-in's context current again, possibly after the plug-in destroyed it: AbleCraft draws into the plug-in's surface or a destroyed context, a black window or a driver crash.
- **Held back:** 2026-12-21 UTC. It came in with a fix (#727's, `698c9e76`), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Remember which API AbleCraft draws through (the one current when the first keep was made), always save and restore that API, and release the other API's context when it changed (eglMakeCurrent with NO_SURFACE and NO_CONTEXT). Needs a Linux try-out.
- **Checked 2026-12-22 00:20 UTC (fix run 4 validation, `499a0998`): the logic is proven, not moved.** `glkeep::tests::a_plug_ins_egl_context_is_never_taken_for_ablecrafts_glx` fails when the API is picked afresh at every keep, and when the plug-in's context is not let go of. But `state`, `make_current` and `release` are test stand-ins, and the Linux calls (eglMakeCurrent, glXMakeContextCurrent) never run: try-out 727 on Linux is still needed.

### - [x] 923. Double-clicking a track's lower edge in the Arrangement never resets its height (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 09:22 UTC. The lane's lower edge senses clicks as well as drags (as the header's own resize area does), so its double-click resets the height as the hint says (`App::arrange_view`, src/arrange.rs).
- **To verify:** `arrange::menu_delete_tests::double_clicking_a_lanes_lower_edge_resets_its_height` (a 160-point lane, two clicks on its lower edge through the harness: back at its usual height; checked to fail with the drag-only edge).

`src/arrange.rs:1802`: The edge response senses DRAG only; `double_clicked()` needs CLICK sense, so the hint's 'double-click: back to its usual height' does nothing.

**Fix:** Sense::CLICK | Sense::DRAG, as `arrhead_h`. Test through the harness: a double-click resets lane_h.

### - [x] 924. An Arrangement clip made longer by its right edge runs over the next clip and both play (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 09:34 UTC. Letting go of a clip's right edge lands the clip as a moved clip is landed (`land_arr_clip`): the clips it now lies over are cut where it ends (the `Drag::ArrResize` release in `App::arrange_view`, src/arrange.rs).
- **To verify:** `arrange::time_selection_tests::a_clip_made_longer_over_the_next_one_takes_its_place` (clip 0-4 dragged by its right edge to beat 10 over clip 8-12 through the harness: no clips over each other; checked to fail, (0, 10) over (8, 4), without the fix).

`src/arrange.rs:1243`: The ArrMove release lands the clip and cuts what is under it; the ArrResize release only clears the drag.

**Fix:** Call `land_arr_clip` on ArrResize release (or cap at the next clip). Test: resizing over the next clip leaves no overlap.

### - [x] 925. The Arrangement time selection keeps raw track numbers when tracks are deleted, moved, inserted, pasted or undone (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 09:43 UTC. The time selection rides on the once-a-frame selection keeping (`App::keep_selection`, `Selection::keep_arr_sel`, src/selkeep.rs): its first and last track are remembered by id, and after an edit or an Undo that nothing set the selection in, they are found again (deleted, moved, inserted, pasted tracks); the selection goes when one of them is gone.
- **To verify:** `arrange::time_selection_tests::the_time_selection_follows_its_tracks_when_one_above_is_deleted` (a band on the third and fourth tracks, the first track deleted: next frame the band is on the same two tracks and Delete cuts their clips only; checked to fail, the band left on raw numbers 2-3, without the fix).

`src/app.rs:2639`: Nothing remaps `arr_sel`'s (t0, t1); after deleting track 1 the band covers other tracks and Delete removes clips from a track never selected.

**Fix:** Remap or clear `arr_sel` in delete_track, move_track, insert/paste/duplicate and after_history, by track uid. Test: delete a track above the band: Delete acts on the same tracks.

### - [x] 926. In the Session View the group and Chain Mixer fold buttons may sit under the header's own click target (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 09:53 UTC. The Session track name plate's click area (`thead`) is registered before the group and Chain Mixer fold buttons drawn on it, as the Arrangement does, so the buttons are on top and take their clicks (`App::track_header`, src/session.rs).
- **To verify:** `session::menu_delete_tests::the_fold_buttons_on_the_name_plates_take_their_clicks` (harness clicks on a group's fold button and on a drum track's Chain Mixer fold button: the group folds, the chains open; checked to fail, the group not folding, on the code before the fix).

`src/session.rs:893`: The `thead` interact covers the whole header and is registered after the buttons; egui gives the click to the last widget, so `groupfold`/`chainfold` may never fire (the Arrangement registers its header first).

**Fix:** Register `thead` before the fold buttons or leave their rects out; check with a harness click on each.

### - [x] 927. Settings check boxes have no screen-reader name, and clicking their text does nothing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 10:00 UTC. `toggle` and `toggle_hint` give the craft check box its text as its own label (`Checkbox::label`), drawn after the box as part of its click target, instead of a separate text beside an unnamed box: screen readers name it, and clicking the text toggles it (src/craftdlg.rs; used by Settings and the MCP page).
- **To verify:** `dialogs::settings_check_tests::a_click_on_a_settings_check_boxs_text_ticks_it` (Settings open in the harness: the check box is found by its text in the accessibility tree, and a click on the text flips Follow; checked to fail with the old helpers).

`src/craftdlg.rs:202`: `toggle`/`toggle_hint` draw an unlabelled `Checkbox::new(Bind)` with a separate Text; Settings uses them 16 times.

**Fix:** Give the checkbox `.label(text)` (or make the text toggle it). Test: the AccessKit tree names each Settings check box.

### - [x] 928. Ctrl + wheel never zooms the Grain Stream, Grain Studio or Drum Sampler sample view (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 10:06 UTC. The sample view reads egui's `zoom_delta()` (where egui puts a Ctrl + wheel) to zoom around the pointer, as the Arrangement does, instead of the scroll delta, which stays 0 with Ctrl held (`App::sample_view`, src/grainview.rs: Grain Stream, Grain Studio, Drum Sampler).
- **To verify:** `grainview::wheel_zoom_tests::ctrl_and_the_wheel_zoom_the_sample_view` (a Grain Stream with a sample in the harness, Ctrl + one wheel step over the waveform: the zoom grows; checked to fail, 1 -> 1, on the old code).

`src/grainview.rs:261`: With Ctrl held, egui puts the wheel only into `zoom_factor_delta`, so `smooth_scroll_delta` is 0 and the zoom never moves.

**Fix:** Read `i.zoom_delta()` when Ctrl is held, as arrange.rs:330. Test through the harness: Ctrl+wheel changes the zoom.

### - [x] 929. One wheel notch over the kit's pads doesn't move the bank (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 10:23 UTC. The pads' bank moves one row (4 pads) per wheel notch, counted from the wheel's own events (a line is a notch, 40 points of a pixel-precise wheel or touchpad one) with the rest carried to the next frame, instead of a smoothed-scroll threshold per frame that a notch spread over frames never passed (`App::kit_rack`, src/kitview.rs).
- **To verify:** `kitview::pad_wheel_tests::one_wheel_notch_moves_the_pads_one_row` (one notch as a smooth-scrolling mouse sends it, 40 points over four frames, over the pads in the harness: the bank moves up one row; checked to fail, the bank staying put, on the old code).

`src/kitview.rs:146`: It wants smooth_scroll_delta.y > 20 in one frame; egui spreads a notch over ~0.1 s (about 13 points a frame at 60 Hz), so only a fast spin moves it, and then by several banks.

**Fix:** Count raw MouseWheel events (as list_first), or add up the smoothed delta and step one row per 40 points. Test: one notch event moves one bank.

### - [ ] 934. Several edits still leave an Arrangement lane out of start order (#855 again: its fix covers the time-selection move) (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/arrange.rs:252`: land_arr_clip's no-overlap return, the copy-drag push (783), the cross-track push (994), split_at_marker (app.rs:5209), place_dropped_clip (app.rs:3085) and record_into (app.rs:206) don't sort.

**Fix:** One rule: every lane insert goes through a helper that sorts by start and re-picks the clip by id.

### - [ ] 935. A clip or sample dropped on an Arrangement lane lands on top of what is there (#618/#538 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/app.rs:3085`: `place_dropped_clip` pushes straight onto the lane; every other path uses replace_range.

**Fix:** Use `replace_range` and pick the clip by id, as arr_new_midi_clip.

### - [ ] 936. A browser clip or sample sent to the device chain lands on a frozen track or a group (#669 again: its guard skips DropTarget::Chain) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/app.rs:3618`: add_item's no_clips_here guard checks Track, Slot and ArrLane; the Clip (3744) and Sample (3819) branches turn Chain into the selected track.

**Fix:** Run no_clips_here on the chosen ti inside both branches (the shared rule at the place the track is chosen).

### - [ ] 937. Comping, the Clip View, Follow Action Chain and Activate still change a frozen track's clips (#815 again: siblings outside its list) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/arrange.rs:1772`: comp_take (1761/1772), clip_view's `*dst = nc` (detail.rs:1088), follow_action_chain (session.rs:1325) and the activate toggle (session.rs:1243) make no clips_locked check.

**Fix:** Call refuse_locked in each, and extend nothing_changes_a_frozen_tracks_clips with them.
