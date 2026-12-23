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

### - [x] 841. An assistant's set_clip_notes with bars on a non-looping clip with an End marker still stops at the old marker (#740 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 17:20 UTC, commit `8b236911` (Cycle 6 medium review, part 2)
- **Fixed:** 2026-12-23 02:35 UTC. As review/solutions.md, with one difference: `model::set_clip_len(c, len)` sets the length and, for a clip that doesn't loop and has an End marker, moves the marker there; it doesn't also clamp the Start marker and loop start, since every reader clamps them already and a clip shrunk and grown back keeps them. Used by set_clip_notes' bars (src/mcp.rs), the Arrangement clip's right-edge resize (src/arrange.rs) and `record_into` growing a clip (src/app.rs). The Arrangement span is now what plays from the Start marker and offset to `clip_end`, and set_info reports a session clip's bars from `clip_end`.
- **To verify:** `mcp::tests::set_clip_notes_bars_move_the_end_marker` (a non-looping 1-bar clip with an End marker, given bars 4 and notes on beats 4-15: `clip_end` is 16 and all 12 notes are heard, in the Arrangement and in a slot; 4 with the marker left).

`src/mcp.rs:643`: `bars` sets only `c.length` (and the Arrangement span); `clip_end` returns `end_marker` for a non-looping clip whenever it is above 0. A 1-bar clip whose End marker sits at beat 4, given bars 4 and notes up to beat 15: the reply says it plays 4 bars, but only the first bar sounds.

**Fix:** When `bars` is given and the clip doesn't loop, also set `end_marker` (to 0 or the new length); check every path that sets a clip's length from an assistant (grep `length =` in mcp.rs). Test: the clip above plays its notes up to beat 15.

### - [x] 856. Mapped Play, clock Stop, Network Sync stop and toggle_play still stop on a stale 'playing' and send the playhead home (#804/#805 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 03:01 UTC. As review/solutions.md: "go home" is opt-in by name - `stop_pressed()` (the old `stop`) is used only by the Stop button, `MapTarget::Stop` and a surface's Stop; `stop()` now means "make sure it is stopped" and decides on the engine's state under its lock (`stop_if_playing` is gone); `play_from_marker()` serves a mapped Play, the Play click, Play From Insert Marker (command and menu). `toggle_play`, Continue Playback, the clock's Start/Continue/Stop and the MCP transport read the engine, not the frame-old `rv.playing` (src/app.rs, src/command_run.rs, src/controlbar.rs, src/menus.rs, src/mcp_live.rs).
- **To verify:** `app::app_tests::a_stale_playing_flag_never_sends_a_stopped_playhead_home` (stopped at bar 8 with `rv.playing` still true: Space, a mapped Play, a clock Stop and Continue Playback keep the marker; a second Stop goes home; the old code went to 0 on Space).

`src/app.rs:6153`: These decide on the one-frame-stale `self.rv.playing` and then call `stop()`, which resets `start_marker` when the engine has already stopped: the mapped Play (`if self.rv.playing { self.stop() }; self.play()`), follow_clock's Stop (line 6213), Network Sync's `Some(false) => self.stop()` (7541) and toggle_play (2131).

**Fix:** Use `stop_if_playing` in all of them (and take the engine lock once in it so check and stop can't race); grep for other `rv.playing` + `stop()` pairs. Test: with the engine stopped but rv.playing still true, each path leaves the insert marker.

### - [x] 860. The rack's chain list can edit the wrong chain or crash after an earlier edit in the same pass (#726 again: its fix covers device tabs) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 03:15 UTC. As review/solutions.md, with one difference: one chain resolver, `chain_in(d, nd, ci)` beside `dev_place` (the drawn place while the chains are as drawn, else the chain holding the same devices; None for an empty chain); every chain-row edit, Duplicate, Extract and Delete goes through it, and Duplicate uses `get(..).cloned()` (no panic). The device section is not cut off when the shapes differ - the #726 test needs its device edits by id to work then - instead its two index-keyed adds (Add Device, a browser drop) go through `chain_in` and the macro-range sliders find their mappings by `dev_place`; an Extract now counts as a reshape too. The zone view's Slice takes its zone by `get` (src/rackview.rs, src/zoneview.rs; the zone view change has no test of its own).
- **To verify:** `rackview::reshaped_rack_tests::chain_row_edits_hit_their_own_chain_after_a_chain_went` (chain A gone from the rack being edited: C's Solo solos C, not B; its Duplicate Chain makes 'C Copy' after C without a panic; on the old code nothing was soloed), with `a_device_click_edits_its_own_device_after_a_chain_went` (#726) unchanged.

`src/rackview.rs:297`: Every chain-row edit looks the chain up in `nd` by its drawn index `ci`: Duplicate (`nd.chains[ci].clone()`, a panic when `nd` is shorter), Delete, On/Solo/Volume/Pan/zone/fade and the macro-range sliders (line 677).

**Fix:** Find the chain in `nd` by a stable identity (a chain id or its first device's uid), or skip the chain-row edits when `nd.chains.len() != d.chains.len()`, as `reshaped` does for devices. Test: with chain 0 removed earlier in the pass, Duplicate on the last chain doesn't panic and Solo hits the right chain.

### - [x] 861. Favorited tunings and template tracks never appear under Favorites, and a template track shares its key with a library clip (#683 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 03:22 UTC. As review/solutions.md, with one difference: `fav_key` is an exhaustive match with no catch-all (tuning:, template:, template_track:, clip:, groove:, effect_preset:, and file: for device presets too, via `item_file`); Favorites gathers from the named lists and then every library list except Samples (a sample favorite is found by its path, and listing every sample each frame would read every file's size); `is_fav` matches the key only; favorites kept the older ways (by name, or by kind and name) become the key of the first row they named, once at start (`App::migrate_favorites`, only when there are any) (src/browser.rs, src/app.rs).
- **To verify:** `browser::tag_and_key_tests::favorites_list_tunings_and_template_tracks_by_their_own_key` (a favorited tuning and template track are listed under Favorites by keys starting tuning: / template_track:, a clip of the track's name isn't marked, an old Tuning:name favorite is brought up to date; on the old code neither was listed), with `favorites_are_kept_by_identity_from_every_list` (#683) unchanged.

`src/browser.rs:971`: Favorites rebuilds its rows only from Drums, Sounds, Instruments, Plug-Ins, All and `file:` keys; none holds `BrowserItem::Tuning` or `TemplateTrack`. A template track's `fav_key` is `Clip:<name>`, the same as a library clip of that name.

**Fix:** Scan Tunings and Templates too and give those items their own key prefix. Test: favorite the Just tuning and a template track: both are listed, and a same-named clip is not marked.

### - [ ] 923. Double-clicking a track's lower edge in the Arrangement never resets its height (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/arrange.rs:1802`: The edge response senses DRAG only; `double_clicked()` needs CLICK sense, so the hint's 'double-click: back to its usual height' does nothing.

**Fix:** Sense::CLICK | Sense::DRAG, as `arrhead_h`. Test through the harness: a double-click resets lane_h.

### - [ ] 924. An Arrangement clip made longer by its right edge runs over the next clip and both play (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/arrange.rs:1243`: The ArrMove release lands the clip and cuts what is under it; the ArrResize release only clears the drag.

**Fix:** Call `land_arr_clip` on ArrResize release (or cap at the next clip). Test: resizing over the next clip leaves no overlap.

### - [ ] 925. The Arrangement time selection keeps raw track numbers when tracks are deleted, moved, inserted, pasted or undone (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/app.rs:2639`: Nothing remaps `arr_sel`'s (t0, t1); after deleting track 1 the band covers other tracks and Delete removes clips from a track never selected.

**Fix:** Remap or clear `arr_sel` in delete_track, move_track, insert/paste/duplicate and after_history, by track uid. Test: delete a track above the band: Delete acts on the same tracks.

### - [ ] 926. In the Session View the group and Chain Mixer fold buttons may sit under the header's own click target (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/session.rs:893`: The `thead` interact covers the whole header and is registered after the buttons; egui gives the click to the last widget, so `groupfold`/`chainfold` may never fire (the Arrangement registers its header first).

**Fix:** Register `thead` before the fold buttons or leave their rects out; check with a harness click on each.

### - [ ] 927. Settings check boxes have no screen-reader name, and clicking their text does nothing (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/craftdlg.rs:202`: `toggle`/`toggle_hint` draw an unlabelled `Checkbox::new(Bind)` with a separate Text; Settings uses them 16 times.

**Fix:** Give the checkbox `.label(text)` (or make the text toggle it). Test: the AccessKit tree names each Settings check box.

### - [ ] 928. Ctrl + wheel never zooms the Grain Stream, Grain Studio or Drum Sampler sample view (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/grainview.rs:261`: With Ctrl held, egui puts the wheel only into `zoom_factor_delta`, so `smooth_scroll_delta` is 0 and the zoom never moves.

**Fix:** Read `i.zoom_delta()` when Ctrl is held, as arrange.rs:330. Test through the harness: Ctrl+wheel changes the zoom.

### - [ ] 929. One wheel notch over the kit's pads doesn't move the bank (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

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
