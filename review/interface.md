# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(74).md`](../ISSUES(74).md).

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

### - [x] 168. The browser does work that grows with the square of the list, every frame (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-08 13:49 UTC, on top of commit `394002a`. `display_order` finds each parent's children in one pass; the filter chips' checks use the picks split by group once (`picked_by_group`, `row_passes`).
- **Fixed:** 2026-12-16 UTC, commit `e696ee6`. The groups' tag lists still searched the list for every row: now a set of tags seen (`browser::group_tags`); the once-a-frame chip lookup is `browser::live_tags`.
- **To verify:** proposed proof (the 2026-12-16 part by the builder who made it): `a_long_list_is_ordered_quickly`, and `many_tags_on_many_rows_stay_quick` (about 20 ms; 370 ms with the search put back, against a 300 ms limit). The checkup of 2026-12-17 found this proof weak (#697: the limit is too close) and a part not covered (#696: the sub-tag chips). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).
- **Checked:** 2026-12-18 UTC, the proof checkup (a separate review): the proof test passes, and fails with its fix taken out; the fix is in part only, the rest is #696, and the test's time limit is too close to tell (#697).
- **Fixed (the rest):** 2026-12-21 00:16 UTC, nothing more to change: its rest, #696 (the sub-tag chips grouped once), is fixed and verified, and #697 made its timing test able to fail (both in FIXED.md). The whole of #168 is now in the code
- **To verify (the rest):** browser::tag_filter_tests::a_long_list_is_ordered_quickly and many_tags_on_many_rows_stay_quick (now compared with a plain pass, #697) for the list order and the groups' tag lists; browser::tag_and_key_tests::finer_tags_are_grouped_once (#696) for the sub-tag chips

`src/browser.rs` (`display_order`) scanned every row for each top-level row, and with filters shown `would_show` and `pass` scanned every row per tag chip, building strings. A folder of 20,000 WAVs is about 4e8 steps a frame: the window freezes.

**Fix:** group children by parent in one pass, and work out the tag sets once per list.

### - [x] 639. Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)
- **Fixed:** 2026-12-16 UTC, commit `fbbda96`. `browser::similar_candidates` keeps the chosen sample's own folder first, then the Places, then the core library, each once, up to the cap.
- **To verify:** proposed proof, by the builder who made the fix: `similar_files_keep_the_samples_own_folder_and_places`. The checkup of 2026-12-17 found the fix incomplete: the Places fill one after another, so the second and later ones are still left out (#695). Moved back from FIXED.md on 2026-12-18 (a fix's own author doesn't validate it).
- **Checked:** 2026-12-18 UTC, the proof checkup (a separate review): the proof test passes, and fails with its fix taken out; the fix is in part only, the rest is #695.
- **Fixed (the rest):** 2026-12-21 00:16 UTC, nothing more to change: its rest, #695 (the cap shared among the Places), is fixed and verified (FIXED.md). The whole of #639 is now in the code
- **To verify (the rest):** browser::tag_filter_tests::similar_files_keep_the_samples_own_folder_and_places (the sample's own folder and the Places first) and similar_files_share_the_cap_among_the_places (#695: every Place gets its share)

`src/browser.rs`: `start_similar` collected the core library's and every Place's samples, sorted them by path and cut them to `SIMILAR_MAX` (5,000) with `truncate`, so every path that sorts late was dropped whatever its sound, even those in the chosen sample's own folder.

**Fix:** put the target's own folder and the Places first, or take a fair share from each source, instead of an alphabetical `truncate`.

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
- **Fixed (the rest):** 2026-12-20 23:33 UTC, on top of commit 0d884904. GlKeep also remembers the other OpenGL API's state (on Linux the GLX context, display and drawables, beside the EGL context it keeps) and on drop makes AbleCraft's context current again when either changed: a plug-in making a GLX context current left EGL's as it was, so nothing was put back while GL calls went to GLX
- **To verify (the rest):** glkeep::tests::a_glx_plug_in_beside_egl_gives_the_context_back (EGL unchanged, GLX switched by the editor: AbleCraft's context made current again; fails with Drop comparing only the context, as before). The real case on Linux stays for try-out 727.

`src/glkeep.rs:32`: On Linux and both macOS builds `GlKeep` saves and restores nothing, though plug-in editors there use GLX/EGL or CGL/NSOpenGLContext on the same thread and can change the current context the same way. Example: on macOS or Linux, open and close a plug-in editor that draws with OpenGL: the thread's current context is the plug-in's or none, and AbleCraft's window draws black.

**Fix:** Add a GLX/EGL save and restore (glXGetCurrentContext/glXMakeCurrent, eglGetCurrentContext/eglMakeCurrent) and a CGL one (CGLGetCurrentContext/CGLSetCurrentContext), or make the eframe context current again after each plug-in editor call there; try it on each platform.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the shared save/restore logic is proven on Windows (`GlKeep::drop` without `make_current` fails `the_context_comes_back_after_a_switch`); the new EGL/GLX/CGL code runs only on Linux and macOS, where `every_shipped_system_keeps_the_context` passes in CI, but no check has shown it failing without the fix. Stays for try-out 727.
- **Re-checked 2026-12-21 00:20 UTC (medium review of part 6b, cycle 2, `5cddfc23`):** not fully fixed. On Linux, `glkeep::current()` checks EGL first and returns as soon as EGL has a context; EGL keeps its own current context when a plug-in makes a GLX context current, so after the call `current()` still equals the saved EGL state and `Drop` skips `make_current`, while libglvnd sends GL calls to the API made current last (GLX). With eframe on EGL (its default on Wayland and X11) and a JUCE or VSTGUI editor drawing with GLX, the window still goes black: the #727 symptom. Fix: save both the EGL and GLX states and, on drop, restore AbleCraft's API whenever either differs (or always make the saved API current). Status: fixed in part.

### - [x] 757. A return track's Solo button lights up but changes nothing heard (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 00:00 UTC, commit `680f8bab` (medium review of part 6a, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:00 UTC, on top of commit bc37e8e8, with #756. A soloed return plays alone among the returns, and the tracks' own outputs go quiet while their sends to the soloed return keep feeding it (SoloOut: the output off, sends only to soloed returns); a track's Activator still mutes everything. The mixer dims accordingly
- **To verify:** engine::solo_tests::a_soloed_return_plays_alone (fails with return solos ignored: the level stays the track plus its return; a soloed return nothing is sent to leaves silence)

`src/arrange.rs:2644`: The engine's `any_solo` (engine.rs:3774) looks only at `song.tracks`, and `mix_out` never mutes a return, so a soloed return neither isolates itself nor mutes anything (the mixer strip, session.rs:2345, the same); #681 and #682 clear the returns' solos, but that state has no effect on the sound. Example: click S on Return A while tracks play: it lights up and every track still plays through Main.

**Fix:** Either make a return's solo mute the other tracks' direct outputs while keeping their sends (as the original does), or don't offer Solo on returns; a test.

### - [ ] 758. Holding Nudge Up or Down takes the engine lock every frame, so the window stutters (#82, #290 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-21 00:20 UTC, commit `5cddfc23` (medium review of part 6b, cycle 2, files as they stand)
- **Held back:** 2026-12-21 UTC. It came back after a fix (#82's and #290's lock-free control bar), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/controlbar.rs:470`: `if held { self.engine.lock().nudge = ... }` runs every frame while the button is down, against the rule that the control bar never waits for the engine lock (#82, #290, `settings_and_the_control_bar_wait_for_no_lock`). Example: hold Nudge Up during playback while the engine holds its lock for a long block, a device change or a sync: every frame blocks for the whole hold.

**Fix:** Lock and write `nudge` only when `held` changes (press or release), or pass it through an atomic or the command queue; extend the lock-free test to a held Nudge.

### - [x] 759. Add Interval near the top or bottom of the note range adds exact copies of existing notes (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 00:20 UTC, commit `5cddfc23` (medium review of part 6b, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 01:13 UTC, on top of commit ef12f8ec. Add Interval (clippanel::add_interval) leaves out a copy whose pitch would fall outside 0..127, and one that would land on a note already at that start and pitch, instead of clamping it onto a doubled note
- **To verify:** clippanel::arp_tests::add_interval_makes_no_doubled_notes (fails with the old clamping: three copies added, two of them doubling notes)

`src/clippanel.rs:885`: The new note's pitch is clamped to 0..127 instead of skipped (`Note { pitch: (pitch + iv).clamp(0, 127), ..nc.notes[k] }`), so it lands on the original pitch or on a note already there. Example: a note at 127 (or 120 with +12) gets Add Interval +12: two identical notes play together, a doubled hit, and the stacked note is hard to see or pick.

**Fix:** Skip a note whose shifted pitch falls outside 0..=127, and one that would duplicate a note at the same start and pitch; a test.
