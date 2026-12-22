# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(62).md`](../ISSUES(62).md).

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

### - [x] 727. The fix for the window going black after a plug-in editor opens or closes works only on Windows (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:35 UTC, on top of commit `b0c4cf3e`. `GlKeep` saves and restores the current OpenGL context on every shipped system: WGL on Windows as before, EGL or GLX on Linux (looked up with `dlopen`/RTLD_NOLOAD only in libraries the program already loaded, so nothing is loaded and a system without one is fine), CGL on macOS; the save/restore logic is shared, behind a per-system `sys` module.
- **To verify:** `glkeep::tests::the_context_comes_back_after_a_switch` (a stand-in context switched to a plug-in's, or to none, is current again when the keep ends; seen failing with the restore off) and `glkeep::tests::every_shipped_system_keeps_the_context` (fails on any system whose `sys` module keeps nothing: before the fix, Linux and both Macs - checked by CI there). The real case is try-out 727 in docs/TRY-OUTS.md.
- **Fixed (the rest):** 2026-12-20 23:33 UTC, on top of commit 0d884904. GlKeep also remembers the other OpenGL API's state (on Linux the GLX context, display and drawables, beside the EGL context it keeps) and on drop makes AbleCraft's context current again when either changed: a plug-in making a GLX context current left EGL's as it was, so nothing was put back while GL calls went to GLX
- **To verify (the rest):** glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back (EGL unchanged, GLX switched by the editor: AbleCraft's context made current again; fails with Drop comparing only the context, as before). The real case on Linux stays for try-out 727.
- **Fixed (the rest):** 2026-12-21 21:49 UTC. Rewritten with #788: instead of saving 'whichever API has a context, EGL first' and comparing the other API's state, GlKeep keeps the API AbleCraft draws through (remembered at the first keep on the thread), restores only it, and lets go of a context a plug-in left current in the other API before making AbleCraft's current last - so a GLX editor beside AbleCraft's EGL, and an EGL editor beside AbleCraft's GLX, both give the window its context back
- **To verify (the rest):** glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back and glkeep::tests::a_plug_ins_egl_context_is_never_taken_for_ablecrafts_glx (test stand-ins for EGL and GLX, on every system); the real case is try-out 727 on Linux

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

### - [x] 804. MCP transport stop with a bar, sent while stopped, puts the playhead at bar 0 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:10 UTC, commit `e8076dc4` (Cycle 4 medium review, part 2)
- **Fixed:** 2026-12-22 11:00 UTC. The MCP transport stop uses the new `App::stop_if_playing` (stops a running transport; a stopped one stays put), so the bar just given stays (`src/mcp_live.rs`, `src/app.rs`).
- **To verify:** `mcp_live::wait_tests::a_stop_with_a_bar_while_stopped_keeps_the_bar` (fails with `stop()` back: the playhead goes to bar 0).

`src/mcp_live.rs:1649`: The handler calls `set_position(beat)` and then `self.stop()`; `App::stop` sets `start_marker = 0` when the engine is not playing (app.rs:2140). transport {action:"stop", bar:8} while stopped leaves the playhead at bar 0 while the answer says "moved to bar 8, stopped"; a plain stop while stopped also sends it home.

**Fix:** Call `stop()` only while playing, or apply the bar after the stop.

### - [x] 805. Play From Insert Marker plays from the Set's start when pressed while stopped (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 10:10 UTC, commit `e8076dc4` (Cycle 4 medium review, part 2)
- **Fixed:** 2026-12-22 11:00 UTC. Play From Insert Marker runs `App::stop_if_playing` then `play`: stopped, the playhead stays at the insert marker (`src/command_run.rs`).
- **To verify:** `command_run::tests::play_from_insert_while_stopped_starts_at_the_marker` (fails with `stop()` back: it plays from beat 0).

`src/command_run.rs:149`: `playback.play_from_insert` runs `self.stop(); self.play();`, and `App::stop` resets `start_marker` to 0 when the engine is not playing. Stopped with the insert marker at bar 17, Ctrl+Space plays from bar 1; the same through MCP `run_command` and the control channel.

**Fix:** Call `stop()` only while playing, or keep `start_marker` across the stop.

### - [ ] 813. Moving a picked block of Session clips while one plays hands the play state along the block to the wrong clip (came in with #794's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)

`src/app.rs:3005`: `move_slot_block` calls `carry_play_state` move by move, so a clip moved onto a slot a later move reads from is carried again. Clips in scenes 0-2 picked, scene 0 playing, the block dragged down one: playing.slot goes 1, then 2, then 3, and the engine plays the clip that was in scene 2. Sideways moves through the block's tracks cascade the same way. Came in with #794's fix: held back from the next fix run.

**Fix:** Read every source's play state before moving anything, then apply all moves at once.

### - [ ] 814. An old Shift block of Session slots comes back when its last slot is clicked again, and Delete removes the whole old block (came in with #795's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)

`src/session.rs:1076`: A plain click on a filled or empty slot and the right-click pick set `sel.clip` but leave `slot_range`; `slot_block()` only checks that `sel.clip` is the range's end slot. Shift-click A1 to C3, plain-click E5, plain-click C3: the 9-slot block is picked again and Delete empties A1..C3. Came in with #795's fix: held back from the next fix run.

**Fix:** Set `slot_range = None` wherever a plain click or right-click picks a single slot.

### - [ ] 815. Session block moves and deletes change clips on frozen tracks, which the Arrangement refuses (#620's rule; came in with #794/#795's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)

`src/app.rs:3098`: `move_slot_block` only checks that the destination isn't frozen; the slot-block Delete and the single-slot delete never check `frozen`. A block over a frozen track deleted or dragged away removes or moves its clips although its render was made from them; Unfreeze then restores a state that disagrees with the Set. Came in with #794/#795's fix: held back from the next fix run.

**Fix:** Skip or refuse frozen source tracks in `move_slot_block`, the block delete and the single-slot delete, with the Arrangement's notice.

### - [ ] 816. Delete in the Arrangement deletes a Session block that is no longer shown (came in with #795's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)

`src/app.rs:3097`: `delete_selected` takes the slot block (and a single `ClipSel::Slot`) without checking the view, and a Session pick survives the switch to the Arrangement. Shift-pick A1..B4, Tab to the Arrangement, Delete with no time selection: the hidden Session block is emptied. Came in with #795's fix: held back from the next fix run.

**Fix:** Take the slot-block and single-slot branches only in the Session view, or clear the Session pick on a view switch.

### - [ ] 817. A time selection over a folded group shows its members' clips selected, but Delete and moves leave them and still swallow the key (came in with #797/#798's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)

`src/arrange.rs:1990`: `delete_arr_range` and `move_arr_range` walk only `visible_tracks()`; a folded group's members aren't visible and the group holds no clips, so nothing is removed, yet `delete_arr_range` returns true and Delete does nothing at all. Dragging a clip by its title in that range moves nothing of the group either. Came in with #797/#798's fix: held back from the next fix run.

**Fix:** Include a folded group's `group_members` in the range (and in moves), or return false and say so when nothing could be touched.

### - [x] 818. A greyed-out button still takes clicks and reads as enabled: `press_sense` turns a hover-only sense into a click (came with the CraftLibs press targets) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:25 UTC, commit `1d3f8ead` (Cycle 4 medium review, part 6b)
- **Fixed:** 2026-12-22 11:12 UTC. A target asked to sense hover only (a greyed-out button) is inactive: it senses hover alone and is disabled in the accessibility tree (`PressTarget::active`, set by `press_sense` from whether the sense clicks or drags; `src/craftpress.rs`).
- **To verify:** `clippanel::greyed_button_tests::a_greyed_out_button_takes_no_click_and_reads_disabled` (fails with every target active: the greyed Set button clicks and reads enabled).

`src/craftpress.rs:130`: `press_sense` passes only `sense.senses_drag()` on to `press`, so every sense that doesn't drag becomes a click target; `Sense::hover()` callers that disable a button (`clippanel::flat_btn`, `set_btn`: Set Start/End while the clip isn't playing, Warp x2 and :2 with Warp off) now report `clicked()`, swallow the click, and are named as enabled buttons in the accessibility tree. Only the callers' own guards stop a wrong edit today.

**Fix:** Give a hover-only sense no click in `press`/`press_sense`, and mark the node disabled.

### - [x] 819. Every Chorus mode button is named "High-pass on what goes into the chorus" for screen readers (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:25 UTC, commit `1d3f8ead` (Cycle 4 medium review, part 6b)
- **Fixed:** 2026-12-22 11:18 UTC. Each Chorus mode button is named by its mode and picked when on (`src/devview.rs`). The cause was the converter that named the press targets from the first hint nearby: the same fault was fixed in the other button rows it reached - the Monitor In/Auto/Off buttons, the returns' Pre/Post switches and the rack's Mix/Key/Vel/Chain tabs (`src/session.rs`, `src/rackview.rs`), named by their own labels with their picked state.
- **To verify:** `devview::chorus_mode_names_tests::each_chorus_mode_button_has_its_own_name` (fails with the shared name: Classic isn't found).

`src/devview.rs:586`: When the mode buttons became press targets, the high-pass switch's name was copied onto them, so the three mode buttons and the real switch share one name and a screen-reader user can't tell which picks Chorus, Ensemble or Vibrato; the picked mode isn't exposed either.

**Fix:** Name each by its mode (`*name`) and pass its on state.
