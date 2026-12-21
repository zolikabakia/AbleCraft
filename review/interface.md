# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(88).md`](../ISSUES(88).md).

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

### - [ ] 726. The rack view edits chains and devices by position, so a chain inserted or removed in the same pass edits the wrong device or panics (#530/#626 again, in racks) (Medium)

- **Status:** Open
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#530 and #626 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/rackview.rs:481`: Calls like `nd.chains[ci].devices[di].on`, `nd.chains[ci].devices.remove(di)`, `nd.chains[ci].devices[di].params` (line 558) and `nd.chains[ci].mute/solo/vol_db/pan` (145-178) use positions read from the drawn device `d`. Duplicate Chain (`nd.chains.insert(ci+1)`) and `drop_chain`/`remove_chain` run in the same pass before the device section indexes `nd.chains[ci]` with `ci = d.sel_chain`. The kit view fixed this for pads and returns by looking up uids (#530, #626). Example: a chain before the selected one is deleted (or an assistant edit moves the chains) in the same pass as a click on a device's on-dot or knob: out of bounds (panic), or a device in another chain changes.

**Fix:** Look up chains and devices in `nd` by uid as kitview does, or stop drawing the device section after a chain was inserted or removed.

### - [x] 727. The fix for the window going black after a plug-in editor opens or closes works only on Windows (Medium)

- **Status:** Fixed in part
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:35 UTC, on top of commit `b0c4cf3e`. `GlKeep` saves and restores the current OpenGL context on every shipped system: WGL on Windows as before, EGL or GLX on Linux (looked up with `dlopen`/RTLD_NOLOAD only in libraries the program already loaded, so nothing is loaded and a system without one is fine), CGL on macOS; the save/restore logic is shared, behind a per-system `sys` module.
- **To verify:** `glkeep::tests::the_context_comes_back_after_a_switch` (a stand-in context switched to a plug-in's, or to none, is current again when the keep ends; seen failing with the restore off) and `glkeep::tests::every_shipped_system_keeps_the_context` (fails on any system whose `sys` module keeps nothing: before the fix, Linux and both Macs - checked by CI there). The real case is try-out 727 in docs/TRY-OUTS.md.
- **Fixed (the rest):** 2026-12-20 23:33 UTC, on top of commit 0d884904. GlKeep also remembers the other OpenGL API's state (on Linux the GLX context, display and drawables, beside the EGL context it keeps) and on drop makes AbleCraft's context current again when either changed: a plug-in making a GLX context current left EGL's as it was, so nothing was put back while GL calls went to GLX
- **To verify (the rest):** glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back (EGL unchanged, GLX switched by the editor: AbleCraft's context made current again; fails with Drop comparing only the context, as before). The real case on Linux stays for try-out 727.

`src/glkeep.rs:32`: On Linux and both macOS builds `GlKeep` saves and restores nothing, though plug-in editors there use GLX/EGL or CGL/NSOpenGLContext on the same thread and can change the current context the same way. Example: on macOS or Linux, open and close a plug-in editor that draws with OpenGL: the thread's current context is the plug-in's or none, and AbleCraft's window draws black.

**Fix:** Add a GLX/EGL save and restore (glXGetCurrentContext/glXMakeCurrent, eglGetCurrentContext/eglMakeCurrent) and a CGL one (CGLGetCurrentContext/CGLSetCurrentContext), or make the eframe context current again after each plug-in editor call there; try it on each platform.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the shared save/restore logic is proven on Windows (`GlKeep::drop` without `make_current` fails `the_context_comes_back_after_a_switch`); the new EGL/GLX/CGL code runs only on Linux and macOS, where `every_shipped_system_keeps_the_context` passes in CI, but no check has shown it failing without the fix. Stays for try-out 727.
- **Re-checked 2026-12-21 00:20 UTC (medium review of part 6b, cycle 2, `5cddfc23`):** not fully fixed. On Linux, `glkeep::current()` checks EGL first and returns as soon as EGL has a context; EGL keeps its own current context when a plug-in makes a GLX context current, so after the call `current()` still equals the saved EGL state and `Drop` skips `make_current`, while libglvnd sends GL calls to the API made current last (GLX). With eframe on EGL (its default on Wayland and X11) and a JUCE or VSTGUI editor drawing with GLX, the window still goes black: the #727 symptom. Fix: save both the EGL and GLX states and, on drop, restore AbleCraft's API whenever either differs (or always make the saved API current). Status: fixed in part.
- **Checked:** 2026-12-21 02:55 UTC, a separate validation at `62029a3b`: the restore logic is proven on Windows through the test stand-ins: `glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back` fails with `Drop` comparing only the context, not the GLX one beside it. The two tests named in To verify still pass with that change, so they don't prove #727. The real GLX query (`sys::other()`) runs only on Linux and was not exercised: it stays not verified until a Linux try-out (727 in docs/TRY-OUTS.md) shows a GLX plug-in editor opening and closing without the window going black.
- **Re-checked:** 2026-12-21 05:05 UTC, cycle 3 review: the fix may not work where it is meant to. With AbleCraft on EGL and the plug-in on GLX, the restore only calls eglMakeCurrent with the EGL context already current, and the plug-in's GLX context stays current; with libglvnd that can short-circuit, so GL keeps going to the GLX vendor and the window stays black. The next GlKeep also takes the plug-in's GLX state as its baseline in `other`. Rest of the fix: release GLX first (glXMakeContextCurrent(dpy, 0, 0, NULL)), or make EGL not current and then current again, and check it on a Mesa/glvnd system. The mirror case is #788.
- **Held back:** 2026-12-21 UTC. Its fix is in question and needs a Linux system to prove, so it is left out of the next fix run with #788; the person decides when it goes back to the builder.

### - [ ] 758. Holding Nudge Up or Down takes the engine lock every frame, so the window stutters (#82, #290 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-21 00:20 UTC, commit `5cddfc23` (medium review of part 6b, cycle 2, files as they stand)
- **Held back:** 2026-12-21 UTC. It came back after a fix (#82's and #290's lock-free control bar), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/controlbar.rs:470`: `if held { self.engine.lock().nudge = ... }` runs every frame while the button is down, against the rule that the control bar never waits for the engine lock (#82, #290, `settings_and_the_control_bar_wait_for_no_lock`). Example: hold Nudge Up during playback while the engine holds its lock for a long block, a device change or a sync: every frame blocks for the whole hold.

**Fix:** Lock and write `nudge` only when `held` changes (press or release), or pass it through an atomic or the command queue; extend the lock-free test to a held Nudge.

### - [x] 782. With Record on, notes are recorded into unarmed MIDI tracks whose Monitor is In (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:50 UTC, commit `212d3f62` (Cycle 3 medium review, part 6a)
- **Fixed:** 2026-12-21 04:30 UTC, A played note is recorded only into armed tracks (or, while none is armed, the selected one); a track that only monitors the keyboard with Monitor In still hears it but keeps its clips
- **To verify:** app::app_tests::an_unarmed_monitor_in_track_hears_but_does_not_record (plays a note through live_key with Record on, track A armed and track B unarmed on Monitor In: fails without the fix, B gets a recorded note)

`src/app.rs:3740`: `live_targets` routes notes to every MIDI track with Monitor In (`monitor == 0`), armed or not, and `live_key` passes the same targets to `record_note`, which writes into each one's playing clip or arrangement lane. Track A armed, track B unarmed with Monitor In: Record and play, and B gets a new "Recording" clip in the Arrangement, or its playing Session clip is changed (with Overdub off, its notes deleted).

**Fix:** When recording, write only to targets that are armed (or auto-armed); keep `live_targets` for monitoring. Test: Record with an unarmed Monitor-In track leaves its clips unchanged.

### - [x] 783. Bounce to New Track of a split or trimmed arrangement clip renders the clip from its own start, not the piece (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:50 UTC, commit `212d3f62` (Cycle 3 medium review, part 6a)
- **Fixed:** 2026-12-21 04:35 UTC, Bounce to New Track of an arrangement clip renders the piece as it plays there (bounce_piece: from its offset, with its fades and loop) and the bounced audio clip's markers, loop start, warping, pitch and clip envelopes are reset, since the render already played them
- **To verify:** app::app_tests::bouncing_a_split_piece_renders_that_piece (splits a MIDI clip whose only note is in the left half and bounces each piece through bounce_to_new_track: fails without the fix, the right piece's audio has the note)

`src/app.rs:5207`: `bounce_selected` hands only `a.clip` to `bounce_clip`, which renders the whole clip from its beginning and places it at `a.start`; the piece's `offset` and fades are dropped, and the copy keeps the MIDI clip's `start_marker` and loop settings, which may be applied again on playback. Split a 4-bar MIDI clip at bar 3 and bounce the right piece: the audio sits at bar 3 but plays bars 1-2.

**Fix:** Pass the ArrClip's offset into the render, or set the new ArrClip's `offset` and fades; reset `start_marker`/`loop_start` on the bounced clip. Test: bouncing the second half of a split clip gives the audio of that half.

### - [x] 784. Dragging a device by its title lands one place off when the chain holds a device of an unknown kind (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:50 UTC, commit `212d3f62` (Cycle 3 medium review, part 6a)
- **Fixed:** 2026-12-21 06:44 UTC, device_drag_frame works out the drop place from the device index kept with each panel rect (dev_rects[k].0), so a device of an unknown kind, which draws no panel, no longer makes a drag land one place off
- **To verify:** detail::unknown_device_drag_tests::a_drag_past_an_unknown_device_lands_where_dropped (draws the chain through device_chain with an unknown device and drops a dragged chorus past the reverb: fails without the fix, nothing moves)

`src/detail.rs:2947`: `device_drag_frame` counts the panel rects left of the pointer and uses that count as a device index, but `device_panel` adds no rect for a device with no `info()` that isn't a hosted plug-in (an unknown kind, e.g. from a newer Set). In [Synth, <unknown>, EQ, Reverb] only three rects exist: dragging Reverb to just after EQ moves it before EQ, and other drags land one place off.

**Fix:** Work out the target from the device index stored in each `dev_rects` entry (`dev_rects[k].0`), not the rect's position. Test: with an unknown device in the chain, a drag lands where it is dropped.

### - [x] 785. Deleting a take lane while recording sends later notes into the wrong take (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:50 UTC, commit `212d3f62` (Cycle 3 medium review, part 6a)
- **Fixed:** 2026-12-21 06:49 UTC, Delete Take Lane goes through App::delete_take_lane, which also moves the track's recording pass (take_pass) up one when its lane was below the deleted one, and forgets it when its own lane was deleted, so later notes keep going into the pass's own take
- **To verify:** app::app_tests::deleting_an_earlier_take_lane_keeps_the_pass_in_its_take (records through record_note, deletes an earlier lane, records again: fails without the fix, a new lane splits the take)

`src/arrange.rs:1683`: Delete Take Lane does `takes.remove(k)` but leaves `self.take_pass` (each track's current take-lane index) unchanged, and `record_note` only checks `k < tr.takes.len()`. Recording into lane 1 with lane 0 deleted sends notes into the older take now at index 1; recording into lane 2 makes a new lane instead and splits the take.

**Fix:** On removing lane k, drop the track's `take_pass` entry if it equals k and lower it by one if it is greater. Test: delete an earlier lane mid-pass; the notes keep going into the same take.

### - [x] 786. After a track is moved or a track is inserted, the Ctrl+click clip selection names clips on other tracks (#546's fix doesn't cover it) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:50 UTC, commit `212d3f62` (Cycle 3 medium review, part 6a)
- **Fixed:** 2026-12-21 06:55 UTC, move_track maps the Ctrl+click picks (sel.multi) through the same old-to-new table as the selected track and clip, and a track put in by insert_track or Bounce to New Track moves the picks on it and after it down one (Sel::track_inserted)
- **To verify:** app::app_tests::the_ctrl_click_picks_follow_a_track_move_and_insert (picks clips on tracks 1 and 3, then move_track and insert_track: fails without each part, the picks name other tracks' clips)

`src/app.rs:2709`: `move_track` remaps `sel.track()`, `sel.clip()` and `head_sel_at` but not `sel.multi()`, which holds (track index, clip index) pairs; `bounce_selected` (add_track at ti+1) shifts track indices without remapping either. Ctrl+click clips on tracks 1 and 3, drag track 3 above track 1: dragging the selection also moves the clip now at that index on another track.

**Fix:** Map `sel.multi()` through `new_of` in `move_track`; shift it, or clear it, after inserting a track. Test: after a track move the multi selection names the same clips.

### - [x] 787. Duplicate Return copies the tracks' sends to the copy but not the other returns' sends (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:50 UTC, commit `212d3f62` (Cycle 3 medium review, part 6a)
- **Fixed:** 2026-12-21 07:00 UTC, Duplicate Return also gives the copy (put last) its sends from the other returns: a return before the original sends the copy what it sends the original, one after it (whose send back to the original isn't heard) sends nothing, and the original doesn't feed its copy
- **To verify:** session::duplicate_return_tests::the_returns_feed_a_copy_as_they_feed_the_original (B feeding A at 50 %, duplicate_return on A: fails without the fix, B feeds the copy nothing)

`src/session.rs:1937`: `duplicate_return` sizes and fills `sends` only for `self.song.tracks`, while return tracks have sends too (`fix()` resizes `returns[*].sends`); the copy also keeps the original's send row, its send to the original included. Return B sending 50 % into Return A: duplicate A, and B → A Copy is 0, so the copy sounds different from A.

**Fix:** Run the same loop over `self.song.returns` (skipping the new one), and decide what the copy's send to itself and to the original should be. Test: a return feeding A also feeds A's copy at the same level.

### - [ ] 788. On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-21 05:05 UTC, commit `b6e3bc7c` (Cycle 3 medium review, part 6b)

`src/glkeep.rs:213`: `sys::current()` always checks EGL first. After the restore puts GLX back, the plug-in's EGL context stays current, so the next `GlKeep::new()` saves (EGL, plug-in context) as "ours" and its Drop makes the plug-in's context current again, possibly after the plug-in destroyed it: AbleCraft draws into the plug-in's surface or a destroyed context, a black window or a driver crash.
- **Held back:** 2026-12-21 UTC. It came in with a fix (#727's, `698c9e76`), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Remember which API AbleCraft draws through (the one current when the first keep was made), always save and restore that API, and release the other API's context when it changed (eglMakeCurrent with NO_SURFACE and NO_CONTEXT). Needs a Linux try-out.

### - [x] 789. Arrow keys in the browser get stuck once two visible rows share a name: Down never passes the second one (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 05:05 UTC, commit `b6e3bc7c` (Cycle 3 medium review, part 6b)
- **Fixed:** 2026-12-21 04:40 UTC, The browser keeps the selected row's identity (folder, device and file or item: browser_sel_key) beside its name; the arrow keys, the highlight and the Tags row go by it, so rows of one name in different folders are told apart
- **To verify:** browser::tag_and_key_tests::arrow_keys_step_past_two_rows_of_one_name (presses Down three times through browser_keys over two Kick 01.wav rows in different folders: fails without the fix, stuck on the second Kick 01.wav)

`src/browser.rs:2114`: `browser_sel` stores only the row's name, and `cur` is the first visible row with that name, so from the second duplicate Down goes to first+1, the second again. Same file names in different folders or Places, or presets with one name under different devices, are common: with Kicks/Kick 01.wav and Kicks2/Kick 01.wav both open, rows below can't be reached by keyboard and both show as selected.

**Fix:** Store a row key (the path, `fav_key(r)`, or category, parent and name) instead of the bare name, and match on it. Test: two rows of one name; Down steps past both.

### - [x] 790. Rack chains, device tabs and Multi Sampler zones that don't fit in the panel can't be seen or picked (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 05:05 UTC, commit `b6e3bc7c` (Cycle 3 medium review, part 6b)
- **Fixed:** 2026-12-21 04:49 UTC, A rack's chain list scrolls when its chains don't fit (mouse wheel, or the up/down arrows by the Chains title, with a 'first-last/total' count) and follows the selected chain; its device tabs get left/right arrows and keep the selected tab in view; a Multi Sampler's zone rows are at least 6 px, scroll with the wheel and follow the picked zone, with < and > buttons to step through them
- **To verify:** rackview::overflow_tests::a_twelve_chain_rack_lets_the_last_chain_and_device_be_picked (draws a 12-chain rack through detail_view in a 300 px panel and clicks the arrows: fails without the fix, no way to the last chain)

`src/rackview.rs:108`: The chain list `break`s once a row passes `rows_top + row_space`, and the device tabs (line 469) at `devs_r.right()`, with no scrolling and no overflow marker; the Multi Sampler zone list does the same (src/zoneview.rs:106). A rack with 12 chains in a 230 px panel never draws chains 9-12, which still play but can't be selected, deleted or soloed; long device names hide the last tabs; 200 sliced zones are mostly unreachable.

**Fix:** Give the lists a scroll offset (ScrollArea or a wheel-driven offset), or at least show and allow selecting the overflow (a "more" drop-down). Test (ui): a 12-chain rack lets the last chain be selected.

### - [x] 791. Arpeggiate silently deletes chords once the note limit is reached (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 05:05 UTC, commit `b6e3bc7c` (Cycle 3 medium review, part 6b)
- **Fixed:** 2026-12-21 04:55 UTC, Arpeggiate keeps room for the chords still to come and arpeggiates a chord only when all of its arpeggio fits under the note limit; a chord that doesn't fit (or has no usable length) stays as it was, and the status says how many were left
- **To verify:** clippanel::arp_tests::arpeggiate_past_the_limit_keeps_the_chords_it_cant_do (arpeggiate on a clip 40 notes under the limit with two chords and a long pad: fails without the fix, the second chord cut to 8 notes)

`src/clippanel.rs:1418`: Every targeted note is removed from `keep` first; each group's arpeggio then gets `count = ...min(MAX_GEN_NOTES - keep.len())`, which drops to 0 once earlier groups or the untouched notes fill the 100,000-note limit, so later chords are neither arpeggiated nor kept, while the status still says "Arpeggiated into N notes". A long pad plus later chords at a 1/32 rate, or a clip already near 100,000 notes, loses them.

**Fix:** When `count` is 0 or too small, push the group's original notes back into `keep`, or check the total before changing anything and refuse with a message. Test: an arpeggiate past the limit keeps every chord it can't arpeggiate.

### - [x] 793. Session view: dragging a box over several clips does not select or highlight them (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 07:52 UTC, commit `e3e66248` (the person's report: "when dragging over multiple clips they aren't highlighted, they cannot be dragged like a group, deleting only works one by one")
- **Fixed:** 2026-12-21 12:28 UTC, on top of commit 07892fa4. A drag that starts on an empty slot draws a box: each frame the slot under the pointer becomes the other corner of the picked block (App::slot_box_frame), so every slot it covers is picked and drawn highlighted - clips lighter with a white edge, empty slots light blue - as Ableton Live does (watched in Live 12 by scripted mouse and screenshots only)
- **To verify:** session::slot_block_tests::a_box_drag_picks_every_slot_it_covers (drives the whole app with simulated mouse input: fails without the fix, nothing is picked); seen by screenshot on the demo Set in the running app

`src/session.rs` (the Session view's clip grid): In the Session view, a drag over empty space across several clip slots draws no selection and leaves the clips unselected, so they show no highlight; only a single click picks a clip.

**Fix:** A box drag (marquee) in the Session view selects every clip slot it covers and highlights them, as Ctrl/Shift+click picks do. **Test:** drive the drag with the mouse in the Session view harness: the covered clips are selected and drawn highlighted.

**How to check (the person, 2026-12-21):** with Ableton running, the builder may use a script that moves the mouse and clicks, open Ableton's demo project and observe how its Session view behaves, through screenshots only (clean room: observing the running program is allowed; never read Ableton's files or code, never copy its artwork). Compare with AbleCraft's own `--screenshot` and a test through the real mouse path.

### - [x] 794. Session view: several selected clips cannot be dragged as a group (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 07:52 UTC, commit `e3e66248` (the person's report: "when dragging over multiple clips they aren't highlighted, they cannot be dragged like a group, deleting only works one by one")
- **Fixed:** 2026-12-21 12:28 UTC, on top of commit 07892fa4. Dragging one clip of a picked block carries the whole block (App::move_slot_block): every clip in it moves by the same tracks and scenes - Ctrl or Alt copies them - as one Undo step, playing clips keep playing where they land, and the clips where they landed stay picked; when any of them can't land (past the grid's edge, a track of the other kind, a group or a frozen track) nothing moves and the status says why
- **To verify:** session::slot_block_tests::dragging_a_picked_clip_moves_the_block_as_one_step (box-selects three clips, drags one, then Ctrl+drags, each followed by one Undo, through the whole app with simulated mouse input: fails without the fix, only the dragged clip moves); seen by screenshot on the demo Set

`src/session.rs` (the Session view's clip grid): With more than one clip selected, dragging one of them moves only that clip; the others stay in place.

**Fix:** Dragging any selected clip moves the whole selection by the same track/scene offset (copy with Ctrl, refused or clamped at the grid's edges), as one Undo step. **Test:** select three clips, drag one with the mouse: all three move; Undo puts them back.

**How to check (the person, 2026-12-21):** with Ableton running, the builder may use a script that moves the mouse and clicks, open Ableton's demo project and observe how its Session view behaves, through screenshots only (clean room: observing the running program is allowed; never read Ableton's files or code, never copy its artwork). Compare with AbleCraft's own `--screenshot` and a test through the real mouse path.

### - [x] 795. Session view: Delete removes only one clip at a time, not the whole selection (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 07:52 UTC, commit `e3e66248` (the person's report: "when dragging over multiple clips they aren't highlighted, they cannot be dragged like a group, deleting only works one by one")
- **Fixed:** 2026-12-21 12:28 UTC, on top of commit 07892fa4. Right-clicking a clip of a picked block keeps the block picked, and the clip menu's Delete then removes every clip in it, as the Delete key does, as one Undo step; the emptied slots stay picked (as in Live)
- **To verify:** session::slot_block_tests::delete_removes_the_whole_block_as_one_step (box-selects three clips, deletes them from the clip's menu and then with the Delete key, each followed by one Undo, through the whole app with simulated mouse input: fails without the fix, the menu's Delete removes one clip); seen by screenshot on the demo Set

`src/session.rs` (the Session view's clip grid): With several clips selected, Delete (and the clip menu's Delete) removes only one clip; the rest stay selected and need deleting one by one.

**Fix:** Delete removes every selected clip as one Undo step. **Test:** select three clips, press Delete: all three are gone; one Undo brings all three back.

**How to check (the person, 2026-12-21):** with Ableton running, the builder may use a script that moves the mouse and clicks, open Ableton's demo project and observe how its Session view behaves, through screenshots only (clean room: observing the running program is allowed; never read Ableton's files or code, never copy its artwork). Compare with AbleCraft's own `--screenshot` and a test through the real mouse path.

### - [x] 796. Arrangement view: dragging a box over several clips does not select or highlight them (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 13:30 UTC, commit `af376c84` (the person's report: "when dragging over multiple clips they aren't highlighted, they cannot be dragged like a group, deleting only works one by one", corrected the same day: "I meant the Arrangement view, not the Session view"); #793-795 are the same in the Session view
- **Fixed:** 2026-12-21 13:46 UTC, on top of commit cf748ff4. A drag begun in a clip's body (below its title) selects time across the tracks and clips it covers, as a drag over empty lanes already did, and the covered clips are drawn tinted; only a drag by the title moves a clip - as Ableton Live does (watched in Live 12 by scripted mouse and screenshots only; a drag on a clip there moved it before, so a drag over several clips never selected them)
- **To verify:** arrange::time_selection_tests::a_drag_begun_on_a_clip_selects_time_across_the_clips (drags from inside a clip across two tracks through the whole app: fails without the fix, the clip is moved and nothing is selected); seen by screenshot on the demo Set

`src/arrange.rs` (the Arrangement view): a drag over several clips (across tracks and time) leaves them unselected and unhighlighted.

**Fix:** A box drag in the Arrangement view selects and highlights every clip it covers (as Live does; check its behaviour first). **Test:** drive the drag with simulated mouse input: the covered clips are selected and drawn highlighted.

**How to check (the person, 2026-12-21):** with Ableton running, the builder may use a script that moves the mouse and clicks, open Ableton's demo project and observe how its Arrangement view behaves, through screenshots only (clean room: observing the running program is allowed; never read Ableton's files or code, never copy its artwork). Compare with AbleCraft's own screenshots and a test through the Arrangement view with simulated mouse input.

### - [x] 797. Arrangement view: several selected clips cannot be dragged as a group (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 13:30 UTC, commit `af376c84` (the person's report: "when dragging over multiple clips they aren't highlighted, they cannot be dragged like a group, deleting only works one by one", corrected the same day: "I meant the Arrangement view, not the Session view"); #793-795 are the same in the Session view
- **Fixed:** 2026-12-21 13:46 UTC, on top of commit cf748ff4. Dragging a clip inside the time selection by its title moves everything in the selection - cut at its edges - by the same beats (on the grid) and lanes, Ctrl or Alt copies it, when let go, as one Undo step (App::move_arr_range, Drag::RangeMove); an outline shows where it will land while dragging; each piece takes the place it lands on, as a paste; the selection moves with it; when any piece can't land (past the first or last track, on a group, a frozen track or one of the other kind) nothing moves and the status says why. As in Live 12, watched by scripted mouse and screenshots only. Automation under the selection doesn't move with it (a single clip's still does)
- **To verify:** arrange::time_selection_tests::dragging_a_clip_in_the_selection_moves_the_selection_as_one_step (selects beats 1-10 over two tracks, drags a clip by its title eight beats, then Ctrl+drags, each followed by one Undo, through the whole app: fails without the fix, only the dragged clip moves); seen by screenshot on the demo Set

`src/arrange.rs` (the Arrangement view): with several clips selected, dragging one moves only that clip.

**Fix:** Dragging any selected clip moves the whole selection by the same time and track offset (Ctrl copies), as one Undo step. **Test:** select three clips, drag one with simulated mouse input: all three move; one Undo puts them back.

**How to check (the person, 2026-12-21):** with Ableton running, the builder may use a script that moves the mouse and clicks, open Ableton's demo project and observe how its Arrangement view behaves, through screenshots only (clean room: observing the running program is allowed; never read Ableton's files or code, never copy its artwork). Compare with AbleCraft's own screenshots and a test through the Arrangement view with simulated mouse input.

### - [x] 798. Arrangement view: Delete removes only one clip at a time, not the whole selection (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 13:30 UTC, commit `af376c84` (the person's report: "when dragging over multiple clips they aren't highlighted, they cannot be dragged like a group, deleting only works one by one", corrected the same day: "I meant the Arrangement view, not the Session view"); #793-795 are the same in the Session view
- **Fixed:** 2026-12-21 13:46 UTC, on top of commit cf748ff4. With a time selection in the Arrangement, Delete - the key, the Edit menu, the edit.delete command and the menu of a clip inside the selection - removes everything inside it on the tracks it spans, cut at its edges (App::delete_arr_range), as one Undo step, and the selection stays, as Ableton Live does (watched in Live 12 by scripted mouse and screenshots only); a click on a clip, or a right-click on one outside the selection, ends the selection, so Delete then takes that clip; Cut is unchanged
- **To verify:** arrange::time_selection_tests::delete_removes_everything_in_the_selection_as_one_step (selects beats 1-10 over two tracks with the mouse, then the Delete key and the clip menu's Delete, each followed by one Undo, through the whole app: fails without the fix, nothing is deleted); seen by screenshot on the demo Set

`src/arrange.rs` (the Arrangement view): with several clips selected, Delete (and the clip menu's Delete) removes only one clip.

**Fix:** Delete removes every selected clip as one Undo step. **Test:** select three clips, press Delete: all three are gone; one Undo brings all three back.

**How to check (the person, 2026-12-21):** with Ableton running, the builder may use a script that moves the mouse and clicks, open Ableton's demo project and observe how its Arrangement view behaves, through screenshots only (clean room: observing the running program is allowed; never read Ableton's files or code, never copy its artwork). Compare with AbleCraft's own screenshots and a test through the Arrangement view with simulated mouse input.
