# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 813. Moving a picked block of Session clips while one plays hands the play state along the block to the wrong clip (came in with #794's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)
- **Fixed:** 2026-12-22 18:30 UTC. As review/solutions.md: one helper, `carry_play_states(moves)`, in three passes - every source's play state read first (the engine synced first only when a destination track is missing), then every source let go, then every destination set (`PlayState { slot: to, .. }`, `arr_off`); called before any slot is written by both `move_slot_block` and `move_session_clip`; `carry_play_state` deleted (`src/app.rs`).
- **To verify:** `session::slot_block_tests::a_moved_block_keeps_each_clip_playing_where_it_lands` (through `move_slot_block`: a playing block moved down one scene plays slot 1 with the clip's own id; two playing tracks moved right each land on their own clip; fails on the old code: the clip was carried on to slot 3).

`src/app.rs:3005`: `move_slot_block` calls `carry_play_state` move by move, so a clip moved onto a slot a later move reads from is carried again. Clips in scenes 0-2 picked, scene 0 playing, the block dragged down one: playing.slot goes 1, then 2, then 3, and the engine plays the clip that was in scene 2. Sideways moves through the block's tracks cascade the same way. Came in with #794's fix: held back from the next fix run.

**Fix:** Read every source's play state before moving anything, then apply all moves at once.

### - [x] 814. An old Shift block of Session slots comes back when its last slot is clicked again, and Delete removes the whole old block (came in with #795's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)
- **Fixed:** 2026-12-22 18:36 UTC. As review/solutions.md: the block's other corner lives in `Selection` (`slot_anchor`, src/selkeep.rs): `set_clip` clears it, so every way of picking a clip lets an old block go; `set_slot_block(anchor, focus)` sets both; `keep` drops it when the clip is followed elsewhere. Every `App.slot_range` use moved over (`slot_block`, `slot_picked`, `extend_slot_block`, `slot_box_frame`, `move_slot_block`, the keyboard step, `pick_scene`, session.rs, `ActMark`) and the field removed (`src/app.rs`, `src/session.rs`).
- **To verify:** `session::slot_block_tests::an_old_shift_block_doesnt_come_back` (mouse events through the window: a Shift block, a click elsewhere, a click on its last slot, Delete takes only that clip; fails with `set_clip` keeping the anchor).

`src/session.rs:1076`: A plain click on a filled or empty slot and the right-click pick set `sel.clip` but leave `slot_range`; `slot_block()` only checks that `sel.clip` is the range's end slot. Shift-click A1 to C3, plain-click E5, plain-click C3: the 9-slot block is picked again and Delete empties A1..C3. Came in with #795's fix: held back from the next fix run.

**Fix:** Set `slot_range = None` wherever a plain click or right-click picks a single slot.

### - [x] 815. Session block moves and deletes change clips on frozen tracks, which the Arrangement refuses (#620's rule; came in with #794/#795's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)
- **Fixed:** 2026-12-22 18:54 UTC. As review/solutions.md: one rule, `App::clips_locked` (a frozen track's clips can't be removed, moved away or edited), with `no_clips_here` built on it for adding and `refuse_locked`/`refuse_new_clip` to say why; asked at the top of each primitive that writes clips: `move_slot_block` (a frozen source refuses the move; a copy is fine), the block delete (skips frozen tracks with the Arrangement's notice), the single-slot delete and the clip menu's Delete (both through the new `delete_slot_clip`), Cut, `crop_session_clip`, `move_session_clip`'s source, `new_midi_clip`, `arr_new_midi_clip`, `record_into_slot`, `place_slot_take` and `record_note` (src/app.rs, src/session.rs, src/arrange.rs). `insert_empty_midi_clip` keeps its own check (now on `clips_locked`): a frozen MIDI track has become an audio track the primitives never reach, and its message says it is frozen.
- **To verify:** `app::app_tests::nothing_changes_a_frozen_tracks_clips` (each command run from the same start on a frozen track; on the old code Delete, block Delete, Cut, a block's Cut, Crop, a dragged clip and a dragged block, Capture MIDI, Session Record, record into a slot, a new MIDI clip, a new Arrangement MIDI clip, a recorded note and an audio take all changed its clips).

`src/app.rs:3098`: `move_slot_block` only checks that the destination isn't frozen; the slot-block Delete and the single-slot delete never check `frozen`. A block over a frozen track deleted or dragged away removes or moves its clips although its render was made from them; Unfreeze then restores a state that disagrees with the Set. Came in with #794/#795's fix: held back from the next fix run.

**Fix:** Skip or refuse frozen source tracks in `move_slot_block`, the block delete and the single-slot delete, with the Arrangement's notice.

### - [x] 816. Delete in the Arrangement deletes a Session block that is no longer shown (came in with #795's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)
- **Fixed:** 2026-12-22 19:01 UTC. As review/solutions.md: `delete_selected` takes the slot-block branch and the single `ClipSel::Slot` branch only in the Session View, and Cut of a Session clip removes it only there (from the Arrangement it is a copy) (src/app.rs).
- **To verify:** `app::app_tests::arrangement_delete_leaves_a_hidden_session_block` (A1..B4 picked in Session, Tab to the Arrangement: Delete and Cut leave all eight clips, a single picked slot too; back in Session, Delete takes the block; fails with the view check off in either place).

`src/app.rs:3097`: `delete_selected` takes the slot block (and a single `ClipSel::Slot`) without checking the view, and a Session pick survives the switch to the Arrangement. Shift-pick A1..B4, Tab to the Arrangement, Delete with no time selection: the hidden Session block is emptied. Came in with #795's fix: held back from the next fix run.

**Fix:** Take the slot-block and single-slot branches only in the Session view, or clear the Session pick on a view switch.

### - [x] 817. A time selection over a folded group shows its members' clips selected, but Delete and moves leave them and still swallow the key (came in with #797/#798's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 11:00 UTC, commit `5f6a6407` (Cycle 4 medium review, part 6a)
- **Fixed:** 2026-12-22 19:11 UTC. As review/solutions.md: one helper, `App::arr_sel_tracks` (the visible lanes in range and every track inside a folded group among them, at any depth), used by `delete_arr_range`, `move_arr_range` and editops' `arr_target` (Consolidate and the other time commands). In a move a member keeps its track when only the time changes; to other tracks it is refused with "unfold <group> to move its tracks' clips to other tracks". `delete_arr_range` gives true only when something was in the range, so Delete otherwise goes on to what is selected (src/app.rs, src/arrange.rs, src/editops.rs).
- **To verify:** `arrange::time_selection_tests::a_time_selection_over_a_folded_group_reaches_its_tracks` (folded group with two members, selection 2..6 on its lane: a move to the next track is refused with the status, a move by 8 beats moves both members' pieces, Delete cuts 2..6 from both, Consolidate joins each; fails on the old code at the move, and with the old track walk in Delete or in `arr_target`).

`src/arrange.rs:1990`: `delete_arr_range` and `move_arr_range` walk only `visible_tracks()`; a folded group's members aren't visible and the group holds no clips, so nothing is removed, yet `delete_arr_range` returns true and Delete does nothing at all. Dragging a clip by its title in that range moves nothing of the group either. Came in with #797/#798's fix: held back from the next fix run.

**Fix:** Include a folded group's `group_members` in the range (and in moves), or return false and say so when nothing could be touched.

### - [x] 826. wait_for_change wakes on an assistant's own launches, transport moves and selections (#497 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 13:40 UTC, commit `48c78cde` (Cycle 5 medium review, part 2)
- **Fixed:** 2026-12-22 18:20 UTC. As review/solutions.md, with one change: what an assistant's call set going is read from the engine's intent before and after the call (`engine_intent`: transport, and each track's clip queued to launch or stop before the one playing) rather than worked out per tool, so every tool that plays, stops or launches is covered. The changes are kept as own targets (`McpState::own_target`, `note_own`); in the wait loop `absorb_own` takes a target that has landed into every waiting snapshot and forgets it, and forgets one given up (no longer queued or playing, or a minute old); a selection the call changed is taken into waiting snapshots at once (`src/mcp_live.rs`; `App::read_engine` opened to the crate for the test).
- **To verify:** `mcp_live::wait_tests::a_wait_ends_on_the_persons_doings_not_the_assistants` (the assistant's quantized scene launch landing during its wait, and its selection during the wait, wake nothing; the person's launch does; fails with the targets off, and with the selection copy off).

`src/mcp_live.rs:1068`: `live_snapshot` leaves out only the assistants' edit steps (`own_edits`); its `playing`, `clips` and `sel` fields also change for `launch`, `transport`, `select` and `run_command`, and a quantized launch starts after the wait began. An assistant that launches scene 2 (queued) and then waits gets "Drums plays scene 2." as if the person did it; one that selects a track and waits gets "The selection moved." at once.

**Fix:** Record the play state, playing clips and selection after each assistant call (including queued launches when they land) and compare with those, or keep a generation counter for what assistants changed. Test: launch + wait and select + wait do not return on the assistant's own change.

### - [x] 838. Capture MIDI and Session Record put a clip into a frozen MIDI track, lost at Unfreeze (#669/#672 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 14:30 UTC, commit `3871d089` (Cycle 5 medium review, part 6)
- **Fixed:** 2026-12-22 18:54 UTC, with #815: `capture_midi` and `session_record` ask `no_clips_here` (the shared rule, `App::clips_locked`) before taking a slot or arming; Capture MIDI's fallback skips frozen MIDI tracks, and a refused capture keeps the played notes for the next try (src/app.rs).
- **To verify:** `app::app_tests::nothing_changes_a_frozen_tracks_clips` (Capture MIDI and Session Record on a frozen track add no clip and arm nothing; both changed it on the old code).

`src/app.rs:2362`: `capture_midi` (around line 2362) and `session_record` (around 2390) check only that the track is MIDI and never call `no_clips_here`, which the drop paths call (lines 3204, 3257, 3542). The clip goes into the frozen track's slots; Unfreeze sets `tt.slots = orig.slots` (line 5772) and it disappears without a message. Recording also arms a track that plays only its rendered audio.

**Fix:** Call `self.no_clips_here(ti)` in both before taking a slot (notify and return on a reason); in `capture_midi`'s fallback skip frozen MIDI tracks. Test: Capture MIDI and Session Record on a frozen track add no clip.

### - [ ] 841. An assistant's set_clip_notes with bars on a non-looping clip with an End marker still stops at the old marker (#740 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 17:20 UTC, commit `8b236911` (Cycle 6 medium review, part 2)

`src/mcp.rs:643`: `bars` sets only `c.length` (and the Arrangement span); `clip_end` returns `end_marker` for a non-looping clip whenever it is above 0. A 1-bar clip whose End marker sits at beat 4, given bars 4 and notes up to beat 15: the reply says it plays 4 bars, but only the first bar sounds.

**Fix:** When `bars` is given and the clip doesn't loop, also set `end_marker` (to 0 or the new length); check every path that sets a clip's length from an assistant (grep `length =` in mcp.rs). Test: the clip above plays its notes up to beat 15.

### - [x] 855. Moving or copying the Arrangement time selection leaves the destination lanes out of start order (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:09 UTC. `move_arr_range` sorts each lane where pieces landed by start once they are all in (src/arrange.rs).
- **To verify:** `arrange::time_selection_tests::a_moved_time_selection_keeps_the_lane_in_order_and_takes_its_automation` (clips at 0, 4 and 10; 10..12 moved to 0: the lane is [0, 4]; [4, 0] on the old code).

`src/arrange.rs:1966`: `move_arr_range` pushes each landed piece onto the end of `arrangement` and never sorts; `replace_range`, `comp_take`, the als loader and the demos all sort, and index-based selection, drawing order, `lane_span` and next/previous-clip logic expect it.

**Fix:** Sort each destination lane by start after the pieces land (or use `Track::replace_range` per piece). Test: move 0..4 past a later clip: the lane is sorted.

### - [ ] 856. Mapped Play, clock Stop, Network Sync stop and toggle_play still stop on a stale 'playing' and send the playhead home (#804/#805 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/app.rs:6153`: These decide on the one-frame-stale `self.rv.playing` and then call `stop()`, which resets `start_marker` when the engine has already stopped: the mapped Play (`if self.rv.playing { self.stop() }; self.play()`), follow_clock's Stop (line 6213), Network Sync's `Some(false) => self.stop()` (7541) and toggle_play (2131).

**Fix:** Use `stop_if_playing` in all of them (and take the engine lock once in it so check and stop can't race); grep for other `rv.playing` + `stop()` pairs. Test: with the engine stopped but rv.playing still true, each path leaves the insert marker.

### - [x] 858. Moving the Arrangement time selection moves the clips but leaves their track automation behind (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:09 UTC. In `move_arr_range` (not a copy, Lock Envelopes off) each source track's automation points inside the selection move by the same beats, taking the place of the points where they land. One difference from the Fix line: as a clip drag's automation (#540), they move along their own track only; a move to other tracks leaves them, since a device's lane has no counterpart on another track (src/arrange.rs).
- **To verify:** `arrange::time_selection_tests::a_moved_time_selection_keeps_the_lane_in_order_and_takes_its_automation` (a Volume ramp at 10-11 under the selection moves to 0-1 and the point that was at 0.5 goes; unchanged on the old code).

`src/arrange.rs:1920`: `move_arr_range`'s doc says everything inside the selection moves, but it never calls `record_clip_automation`/`move_clip_automation`, which clip drags use (#723). A clip with a volume ramp moved from bar 0 to bar 8 plays under the old automation.

**Fix:** Record the selection's automation points per source track and move them by `d` with the clips (to the destination track for dt != 0). Test: the ramp moves with the selection.

### - [ ] 860. The rack's chain list can edit the wrong chain or crash after an earlier edit in the same pass (#726 again: its fix covers device tabs) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/rackview.rs:297`: Every chain-row edit looks the chain up in `nd` by its drawn index `ci`: Duplicate (`nd.chains[ci].clone()`, a panic when `nd` is shorter), Delete, On/Solo/Volume/Pan/zone/fade and the macro-range sliders (line 677).

**Fix:** Find the chain in `nd` by a stable identity (a chain id or its first device's uid), or skip the chain-row edits when `nd.chains.len() != d.chains.len()`, as `reshaped` does for devices. Test: with chain 0 removed earlier in the pass, Duplicate on the last chain doesn't panic and Solo hits the right chain.

### - [ ] 861. Favorited tunings and template tracks never appear under Favorites, and a template track shares its key with a library clip (#683 again) (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/browser.rs:971`: Favorites rebuilds its rows only from Drums, Sounds, Instruments, Plug-Ins, All and `file:` keys; none holds `BrowserItem::Tuning` or `TemplateTrack`. A template track's `fav_key` is `Clip:<name>`, the same as a library clip of that name.

**Fix:** Scan Tunings and Templates too and give those items their own key prefix. Test: favorite the Just tuning and a template track: both are listed, and a same-named clip is not marked.

### - [x] 862. The clip panel's Loop Length can show an impossible value such as 0. 3. 4 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:17 UTC. The Loop Length field's text comes from `loop_len_text`, built on `crate::widgets::bbs_parts` as Start, End and Position are, counted from 0 (src/clippanel.rs). One difference from the Fix line's test: 3.9 beats reads 0. 3. 3, since `bbs_parts` counts whole sixteenths as the other fields do; a hair under 4 beats reads 1. 0. 0.
- **To verify:** `clippanel::loop_len_tests::the_loop_length_never_shows_a_fourth_sixteenth` (3.9 beats in 4/4 reads 0. 3. 3, 3.9999999 and 4 read 1. 0. 0, and 2,000 lengths never show a sixteenth of 4; '0. 3. 4' with the old formula).

`src/clippanel.rs:465`: The field builds its text with `lbt.floor()` and `(lbt.fract() * 4).round()`, which can reach 4; Start, End and Position use `bbs_parts`, which avoids it. A 3.9-beat loop in 4/4 shows 0. 3. 4.

**Fix:** Use `crate::widgets::bbs_parts(span, bar)` and format those parts counted from 0. Test: 3.9 and 3.9999999 beats show 1. 0. 0.

### - [x] 863. Dragging the Pitch box can move a note twice when the selection holds it twice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:17 UTC. The Pitch box drag transposes `tgt` (`target_notes`, the selection each note once) instead of the raw selection list (src/clippanel.rs).
- **To verify:** `app::app_tests::the_pitch_box_moves_a_note_picked_twice_once` (the clip panel drawn, its Pitch box dragged up with the selection [1, 0, 1]: both notes move by the same semitones; 4 and 8 with the old loop).

`src/clippanel.rs:837`: The drag loops over `self.sel.notes()` as is, while `target_notes` sorts and de-duplicates the same list because it can hold repeated indices; a note picked twice moves 2 semitones per step.

**Fix:** Iterate `self.target_notes(nc)` (the de-duplicated selection). Test: a selection with index 3 twice moves every note by 1.

### - [x] 864. The browser's tag filter keeps rows that only share a name with a matching row (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:22 UTC. The tag filter is now one function, `keep_tagged` (the browser calls it): a top-level row stays when it itself matches, by its identity (`row_key`: folder, device and item), or when one of its presets matches; a preset stays when it matches or its device does (a preset knows its device by name only, as the list shows it) (src/browser.rs).
- **To verify:** `browser::tag_filter_tests::the_tag_filter_judges_each_row_as_itself` (two 'Kick 01.wav' in different folders, only one tagged Bass: picking Bass keeps that one only; both with the by-name rule).

`src/browser.rs:1589`: `passed`/`via_child` are sets of names and `retain` checks by name, so a failing row stays when another row of the same name passes, and a preset stays when any device with its parent's name passes (two 'Kick 01.wav' in different folders with different tags).

**Fix:** Collect indices or `row_key`s of passing rows and look parents up by row identity. Test: two same-named samples with different tags: only the tagged one is listed.

### - [x] 866. The status bar's clip overview puts its playhead in the wrong place for a clip whose loop doesn't start at 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:32 UTC. The Clip Overview's playhead comes from `overview_playhead`, which uses `clip_playhead` (the clip panel's, counting the loop and the Start marker) while the transport plays; the old elapsed-over-length sum is gone (src/controlbar.rs).
- **To verify:** `app::app_tests::the_clip_overview_playhead_stays_in_the_loop` (an 8-beat clip looping 4..8, 10 beats in: 0.75 of the strip, beat 6; 0.25 with the old sum; none when stopped).

`src/controlbar.rs:1140`: Progress is `(clock - origin) / length` wrapped over the whole clip, ignoring `loop_start` and the Start marker, so on the second pass of an 8-beat clip looping 4..8 the line sweeps the whole strip.

**Fix:** Reuse `clip_playhead` (used by the clip panel's Set buttons) or map elapsed time as the engine plays it. Test: the overview position after one pass stays in the loop region.
