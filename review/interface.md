# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

### - [x] 424. An effect added to an empty drum pad names its chain after the wrong note (Low)
- **Note:** Validation 2026-12-23 (separate reviewer): no test can tell the fix apart: `KIT_BASE_NOTE` is 0 (src/fx.rs:1074), so `note_name(KIT_BASE_NOTE + i)` and the old `note_name(i)` name the same note; the bug can't happen at the current constant. For the person: close as not reproducible, or keep.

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
- **Note:** 2026-12-24 (validation): the real EGL/GLX tests pass on the Linux CI job tests (ubuntu-24.04) at `7122d621` (step 'Real OpenGL keep (EGL and GLX under Xvfb)'); still to show: the same step failing with the fix undone, and the by-hand look at a real plug-in editor on Wayland.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:02 UTC, commit `156ab2cb` (medium review of part 6b, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 15:35 UTC, on top of commit `b0c4cf3e`. `GlKeep` saves and restores the current OpenGL context on every shipped system: WGL on Windows as before, EGL or GLX on Linux (looked up with `dlopen`/RTLD_NOLOAD only in libraries the program already loaded, so nothing is loaded and a system without one is fine), CGL on macOS; the save/restore logic is shared, behind a per-system `sys` module. The rest, 2026-12-24 02:51 UTC: As review/solutions.md, and the real tests found a bug the stand-ins couldn't: glkeep::real_gl_tests (Linux, ignored in a plain run; hand-written FFI, dlopen of libEGL/libGL/libX11) makes a real EGL and GLX context each; with libglvnd one thread can't have an EGL and a GLX context current at once, so a plug-in's own make-current in the other API failed while AbleCraft's was current (BadAccess from GLX - Xlib's default handler ends the program - and EGL_BAD_ACCESS). GlKeep::new now lets go of AbleCraft's context for the call where both APIs exist, and drop makes it current again (as before, after letting go of what the plug-in left current). glkeep::real_cgl_tests (macOS, not ignored) checks CGL with two real contexts. CI: tools/install-linux-deps.sh adds libegl1 libegl-mesa0 libgl1-mesa-dri libglx-mesa0 xvfb; build.yml's Linux test jobs and review.yml's tests job run the two under xvfb-run (24-bit screen) with ABLECRAFT_REAL_GL=1 and require both to pass
- **To verify:** CI's 'Real OpenGL keep' step passes on ubuntu-22.04, ubuntu-24.04 and review.yml (2 passed); tried in WSL Fedora (Mesa, software GL, libglvnd) 2026-12-24: before the fix both real tests failed (X BadAccess on glXMakeContextCurrent; 'EGL made current' refused), after it both pass; glkeep::tests::where_both_apis_exist_ours_is_let_go_of_for_the_call and the other stand-in tests pass; the macOS jobs run real_cgl_tests; a real plug-in editor on Wayland stays the person's final try-out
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

### - [x] 1045. Feature: a Script window where the person and the AI write and run the same scripts (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-28 20:38 UTC, commit `8a7b4f9b` (asked for by the person; a new feature, not a bug)
- **Fixed:** 2026-12-29 20:00 UTC, in two rounds: round 1 at `a1a76a09` (the engine and the MCP tools), round 2 on top of it (the window). Checked first, as asked: `mlua` 0.12.3 with Luau (`luau0-src` 0.24.1+luau748, C++) and `mlua-sys`, `maybe-dangling`, `bstr` were vendored in `vendor/crates` with their checksums and build offline and locked on Windows (MSVC) and Linux (WSL Fedora 44, g++ 16.2); macOS (both) is built by CI's macOS jobs; the licences (MIT; Zlib/MIT/Apache-2.0; MIT/Apache-2.0) are in `ATTRIBUTION.md`. The engine (`src/script.rs`, nothing of AbleCraft in it, for AudioCraft's #883): Luau sandboxed (no `io`, `os`, `debug`, `require`, `loadstring`, `load`, `getfenv`/`setfenv`, `coroutine`; libraries read-only), `app.<tool>{...}` yields each call to the host, a 10 s time budget through Luau's interrupt (also through a `pcall`), a 64 MB memory limit, at most 20,000 calls and 2,000 output lines; it runs in 12 ms slices so the window stays usable. The host (`src/scriptview.rs`): a run works on a copy of the Set through the MCP tools' own code (`Studio::run`) and the menu commands (`run_command`, on the copy with its own selection, with the repairs every edit gets - `App::repair_edit`, split out of `settle_edits`); at the end the copy becomes the Set as one undo step named "Script"; an error or Stop throws it away; a trial run lists the changes; the engine gets the Set once, at the end; playing and launching wait until the end; a person's edit during the run is kept and the script's result not applied. New MCP tool `set_clip` (name, gain, a steady pan as a flat Pan clip envelope, fades within the clip) for the example; `set_info` lists clip numbers, audio, fades, gain, pan and `beats_per_bar`. MCP tools `script_read`, `script_write` (never asked; lands only when the person changed nothing since the version read, else a conflict with their text, or `mode: beside`), `script_run` (a trial at Read only; a run needs Edit, and with "Ask me" waits for Allow, whose window shows the whole script; a script changed after asking is refused), `script_output`. The window (`src/scripteditor.rs`, View > Script, Ctrl+Alt+P, docked at the right or popped out like the Console): Run, Trial Run, Stop; the editor with Luau in colour, line numbers, a bar per line for who wrote it (you / assistant), the error's line marked red with its message; the output; a beside-proposal panel with Use It / Dismiss; Saved (examples, saved scripts in AbleCraft's `Scripts` folder, a ▶ to open and run one). Manual: chapter 2, "Script window".
- **To verify:** `script::tests::files_network_and_programs_are_out_of_reach`, `script::tests::an_endless_loop_is_stopped`, `script::tests::a_memory_hog_is_stopped`, `script::tests::the_assistants_write_does_not_overwrite_the_persons_typing`, `script::tests::calls_go_to_the_host_and_answers_come_back`, `script::tests::calls_and_values_are_limited`, `script::tests::a_syntax_error_names_its_line`, `script::tests::the_editor_colours_luau`, `scriptview::tests::a_scripts_edits_undo_in_one_step`, `scriptview::tests::an_error_halfway_leaves_the_set_as_it_was`, `scriptview::tests::a_trial_run_changes_nothing`, `scriptview::tests::the_example_fades_short_audio_clips_and_spreads_them`, `scriptview::tests::the_engine_gets_the_result_once`, `scriptview::tests::an_endless_loop_keeps_the_window_usable_and_stop_ends_it`, `scriptview::tests::the_persons_edit_during_a_run_is_kept`, `scriptview::tests::files_and_programs_are_out_of_reach_through_app`, `scriptview::tests::an_assistants_script_follows_the_permission_level`, `scriptview::tests::the_ais_change_does_not_overwrite_the_persons_typing`, `scripteditor::tests::the_window_runs_the_script_and_marks_its_error`, `scripteditor::tests::saved_scripts_come_back`; CI green on the macOS jobs (Luau's C++ built there); a try-out with a real assistant writing while the person types.

The person asked for code-based editing beside the MCP tools (2026-12-28): one script does a whole edit, with loops and conditions, instead of one tool call per change; "make it a window I and the AI write into, so I can see what it does and I can do stuff too".

**The window**
- A dockable Script window: code editor (colours, line numbers, error marks on the line), Run, Trial Run, Stop, an output list, and saved scripts that can be run from a menu. It works without any AI.
- The AI writes into the same window over MCP, live, so the person sees the code before and while it runs, and can change it. Who wrote what is shown. The AI never overwrites what the person is typing: it gets a conflict to read first, or puts its version beside it.
- New MCP tools to read the script, change it, run it and read its output. They follow the assistant's permission level; at the levels that ask first, a script the AI wrote runs only after the person allows it.

**Running**
- A script can only use AbleCraft's own actions (the commands and MCP tools it already has): no files, network, programs or loading of code.
- One undo step for a whole script. An error or Stop puts everything back.
- Trial Run lists what would change and changes nothing.
- Limits on time and memory, so an endless loop stops; the window stays usable and the audio thread is never touched.
- Example: fade every audio clip shorter than one bar and spread them across the stereo field

**Language (decided by the person, 2026-12-28):** Lua, in its Luau version, embedded with the `mlua` crate. It is small, made for running untrusted scripts inside a program (sandbox, a hook to stop a running script, a memory limit), easy to read, known in audio from REAPER, and AIs write it well. To check first: its C++ part builds on every platform the project ships for, and its licence is listed. The same language, window and names in AudioCraft (its #883), so scripts feel the same in both; share the code between the two if CraftLibs is a fit.

**Fix:** build it in two rounds: (1) the script engine with one undo step, trial run, limits and the MCP tools; (2) the window with shared editing and saved scripts. **Tests:** a script's edits undo in one step; an error halfway leaves the Set as it was; an endless loop and a memory hog are stopped; files, network and programs are out of reach; the AI's change does not overwrite the person's typing; a trial run changes nothing.

### - [x] 1085. Keyboard shortcuts used in a plug-in's window also play notes (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Test `plugkeys::shortcut_tests::a_shortcut_in_a_plug_ins_window_plays_no_note` fails without the rule in `note_key`, but `shortcut_held`, which reads Ctrl, Alt and Win from the system, and its use in `plugin_window_keys` were only read. It needs a try-out: the computer MIDI keyboard on, Ctrl+S pressed in the window of a plug-in.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `plugkeys::shortcut_held` and `note_key`: no note starts while Ctrl, Alt or Win is down; notes held end as before.
- **To verify:** `plugkeys::shortcut_tests::a_shortcut_in_a_plug_ins_window_plays_no_note`

`src/plugkeys.rs:43`: `key_down` reads each note key from the system without looking at Ctrl, Alt or the Windows key, and its caller `plugin_window_keys` (src/app.rs) doesn't check them either. Example: The computer MIDI keyboard is on and a synth's editor is in front. The person presses Ctrl+S or Ctrl+A in the plug-in: S or A also plays a note on the selected track, and is recorded if recording is on.

**Fix:** Start no new note while Ctrl, Alt or Win is held, checked with `GetAsyncKeyState`; key releases must still end held notes.

### - [x] 1471. Changes made to a Surround Panner while its track is frozen are lost without a word at Unfreeze (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), broken:** Works for a track frozen with this version (test fails with the fix out), but a Set whose track was frozen before #1337 (commit 3890a2a9) kept no panner on the frozen track, so Track::unfreeze (src/model.rs:4521) takes its Surround Panner as one the person took off and drops it for good; its automation lane stays behind, aimed at nothing. Shown by a test run: track with Gain and Surround Panner, frozen, live devices emptied as the old version did, saved, opened, unfrozen: only Gain comes back. Fix: note at Freeze that the panners were kept live (a field with a serde default of false), and drop or replace a panner at Unfreeze only when it is set; add this case to the test.
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. Unfreeze (now `Track::unfreeze`) keeps the Surround Panner's settings and lanes as they are, and one taken off stays off
- **Fixed:** 2026-12-31 09:25 UTC. A Set notes how its tracks were frozen (`Track::freeze_rules`, 0 in older files). Unfreeze pairs the live panners with the kept ones by id, else in order, and takes one off only when it was really taken off: with this version's Freeze, or when some of an older track's panners are still there. An older Set's track, frozen without its panner, gets it back with its automation
- **To verify:** `frozen_tests::an_older_sets_frozen_track_unfreezes_whole` (older freeze with no panner kept, one kept and moved, one taken off), beside `picks_tests::a_panner_moved_while_frozen_stays_moved`

`src/app.rs:6605`: The panner stays live and editable on a frozen track, but `unfreeze_track` puts back all the old devices and all the old device automation. Example: 5.1 Set, freeze a track with a Surround Panner, move the panner to the rear and hear it there, then unfreeze. The panner jumps back to where it was before the freeze.

**Fix:** Carry the kept panner's settings and lanes over to the restored panner.

### - [x] 1494. Other warnings still use fixed colours in the light themes: 'Missing: file' on a clip (missing.rs:113, contrast 1.0 to 1.3 on a clip's body), the missing devices in a frozen track's list (missing.rs:506), and the red line number of a script's error (scripteditor.rs:423, 1.6 to 2.9) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)
- **Fixed:** 2026-12-31 10:27 UTC. Every such text is on a ground of its own or moved until it reads (4.5:1): "Missing: file" in a clip and a missing sample's row, the script error's line number, a number being typed in the control bar. Siblings found and fixed: the name dragged out of the browser, the "+" of a dragged Session clip
- **To verify:** `view_tests::what_is_missing_and_typed_reads_in_every_theme`, `scripteditor::tests::the_script_window_reads_in_every_theme`

`src/missing.rs:113`: Example: In VectorCraft Medium Light, open a Set with a sample that wasn't found: the file's name on the clip can't be read.

**Fix:** Pass them through missing_ink or theme::ink with their ground.

### - [x] 1495. A Set saved with a MIDI track frozen before #1467 still has Monitor In on the frozen audio track (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)
- **Fixed:** 2026-12-31 09:25 UTC. Opening a Set gives an older version's frozen MIDI track Monitor Auto, once (`freeze_rules` 1), so a Monitor chosen afterwards stays
- **To verify:** `frozen_tests::an_older_sets_frozen_midi_track_is_not_monitored`

`src/app.rs:6203`: Found by reading. Example: Open such a Set with a microphone connected: the live input is still heard through the frozen track until it is unfrozen or its Monitor is changed.

**Fix:** In Song::fix, a frozen track whose original is MIDI gets Monitor Auto (Unfreeze restores the original's).

### - [x] 1496. looking_around_in_a_device_is_no_edit passes when show_in_device changes only the open Set and not the kept step, and doesn't try the mouse wheel over the pads (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)
- **Fixed:** 2026-12-31 09:25 UTC. Test only: after each look around an edit is made and undone, and the view must stay; the mouse wheel over the pads is tried too
- **To verify:** `view_tests::looking_around_in_a_device_is_no_edit`, which fails when `show_in_device` leaves the kept step out

`src/view_tests.rs:330`: Example: The kept step is no longer updated: Undo of a later edit also jumps back to the pad shown before, and no test tells.

**Fix:** After each click make an edit and undo it, and check that the view stays; add a wheel case.

### - [x] 1519. An assistant's version stays beside the editor after the person opens another script, and Use It then puts it over that other script (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. An assistant's version put beside a script goes when another script is opened
- **To verify:** `scripteditor::tests::a_version_put_beside_goes_with_its_script`

`src/script.rs:630`: `Doc::replace`, which opens an example or a saved script, leaves `proposal` set, and no question is asked because the newly opened script counts as saved. Save then writes it over that script's file, also without asking, as the name is its own. Example: While script A is open, an assistant sends `script_write {mode: "beside"}`. The person opens saved script B; the panel still offers "An AI assistant's version, put beside yours". They click Use It, then Save: B's text is replaced by the version meant for A, in the editor and in B's file, with no question.

**Fix:** Clear `proposal` in `Doc::replace`, and an open `Ask::Beside` with it.

### - [x] 1525. A missing plug-in's placeholder cuts off the start of the plug-in's name (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The name is cut on the right only, at the on/off button
- **To verify:** `view_tests::what_is_missing_and_typed_reads_in_every_theme`

`src/missing.rs:138`: The text is drawn 8 px from the title's left edge, but `title.shrink2(vec2(22.0, 0.0))` shrinks the clip rectangle by 22 px on both sides, so the first 14 px are never painted. Example: Open a Set that uses 'Valhalla Room' on a computer without it. The placeholder's title loses its first letter or two, so the name of the plug-in to install can't be read properly.

**Fix:** Clip only the right side, where the remove button is, e.g. `Rect::from_min_max(title.min, pos2(title.right() - 22.0, title.bottom()))`.

### - [x] 1551. A clip dragged sideways and then onto another track leaves the first track's automation shifted for good (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The points a dragged clip carried go back to where the drag began when it leaves for another track
- **To verify:** `arrange::menu_delete_tests::a_clip_gone_to_another_track_puts_the_automation_back`

`src/arrange.rs:1026`: While the clip is on its own lane, `move_clip_automation` moves the points under it; when it crosses to another track, `arr_move_auto.clear()` drops the record without putting them back. Example: Lock Envelopes is off and track 1 has volume automation under a clip at bar 5. Drag the clip right to bar 9, then down onto track 2 and let go. Track 1's points stay four bars late, although the comment there says they stay with the first track.

**Fix:** Move the noted points back to where they were when the drag began, then clear the record.

### - [x] 1552. Just pressing a clip's right edge in the Arrangement can change its length, without any movement (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. One helper for every such handle (`widgets::grabbed`): nothing moves until the pointer has gone 2 px, and the handle keeps its distance from it. The clip's right edge, the loop's ends, and the note editor's loop, Start and End
- **To verify:** `arrange::menu_delete_tests::a_press_on_an_edge_moves_nothing`, `view_tests::a_press_on_the_note_rulers_handles_moves_nothing`

`src/arrange.rs:1088`: The edge senses only drags, so the drag starts on the press, and `ArrResize` at once sets the end to `snap(pointer_beat)`, at least one grid step (up to a beat) after the start. The loop brace's ends (`LoopStart`/`LoopEnd`, from line 1126) and the note editor's loop ends and Start/End flags (`src/detail.rs:2058`, 2062, 2095, 2115) do the same. Example: With a one-beat grid, a clip ends at beat 7.6. Click its right edge once without moving: the end jumps to beat 8 and an undo step is made. A half-beat clip grows to a whole beat and cuts into the clip after it on release.

**Fix:** Keep the grab offset and change nothing until the pointer has moved, as the fade handle does with its 2 px.

### - [x] 1553. An audio recording is lost for good when its file can't be written (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. A take that can't be written beside the Set goes into AbleCraft's own Recorded folder, and is said to; when that fails too the clip keeps the sound, it is tried again every half minute and at each save, and saving, closing and opening another Set say that a recording has no file yet
- **To verify:** `app::recording_tests::a_take_whose_file_cannot_be_written_is_kept`

`src/app.rs:7844`: `take_to_clip` gets the take after it has already been removed from the engine; if `write_render` fails it shows a notice and returns `None`, and every caller then drops the audio. A take that is written but can't be read back (`load_audio(..).ok()?`) vanishes without any notice. Example: The Set lies on a USB stick that is full or was pulled out. Record a five-minute vocal and press Stop: "Couldn't save the recording" appears, no clip is made, and the audio is gone although the computer's own disk had room.

**Fix:** On failure try AbleCraft's own folder (`app_dir()/Recorded`), and keep the take in memory to be saved again if that fails too.

### - [x] 1554. On exit AbleCraft can delete Freeze and Bounce files that a saved Set still uses (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 09:25 UTC. When a Set written this run can't be read back, the renders all stay
- **To verify:** `frozen_tests::a_set_that_cant_be_read_keeps_the_renders`

`src/app.rs:5148`: `sweep_renders` finds out what is used by reading back each Set file written this run, but `filter_map(... .ok())` skips a file that can't be read, so its renders count as unused and are deleted. Example: In a new Set, freeze a track (the render goes to AbleCraft's own folder), save the Set to a USB stick, choose File > New, pull the stick out and quit. The Set file can't be read, so the render is deleted, and the frozen track is silent when the Set is opened again.

**Fix:** When any written Set can't be read, delete nothing (or keep the names each Set used when it was written).

### - [x] 1555. A duplicated scene stops tracks that the original scene leaves playing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The copy takes the stop buttons taken out with it
- **To verify:** `picks_tests::a_duplicated_scene_keeps_its_stop_buttons`

`src/app.rs:3076`: `duplicate_scene` copies the clips, tempo, signature and name, but not the removed stop buttons (`no_stop`); the new row gets ordinary stop buttons from `insert_scene_at`. Example: Remove the stop button of the drum track's empty slot in scene 2, so the drums play on when scene 2 is launched. Duplicate scene 2 and launch the copy: the drums stop.

**Fix:** Copy each track's `no_stop[s]` to `no_stop[s + 1]`.

### - [x] 1556. Capture MIDI can throw away a long held note and everything before it, although the playing never paused (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. The pause that ends what Capture MIDI takes is counted from where the last of the notes before it ends
- **To verify:** `app::recording_tests::capture_midi_keeps_a_note_held_under_a_short_one`

`src/app.rs:2686`: The phrase cut measures the gap from the end of the note that started just before, not from the latest end of any note so far. Example: In 4/4, hold a bass note for four bars, tap a short note in bar 1 and play the next note in bar 4. The gap from the tapped note is over two bars, so the captured clip begins at the bar 4 note and the bass note is missing.

**Fix:** Keep a running maximum of the note ends and compare the next start with that.

### - [x] 1557. Pasting a clip in the Arrangement while the song plays makes playback jump (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. An edit moves the insert marker without moving the song while it plays (`move_insert_marker`). Select Track Content did the same
- **To verify:** `picks_tests::pasting_while_it_plays_plays_on`

`src/app.rs:6024`: `paste` calls `set_position(start + len)` to move the insert marker past the pasted clip, and `set_position` also locates the running engine. Example: The song plays at bar 20 and the insert marker is at bar 5. Press Ctrl+V to paste a four-bar clip: the clip lands at bar 5 and playback leaps from bar 20 to bar 9.

**Fix:** While playing, move only `start_marker`.

### - [x] 1558. A quick drag on a clip envelope point can add a new point instead of moving the one grabbed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:38 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. What was pressed counts, not where the pointer is by the time the drag is known: envelope points and Alt lines in the clip, and in the Arrangement the automation lines and a time selection's start
- **To verify:** `view_tests::a_quick_flick_takes_the_envelope_point_pressed`, `arrange::menu_delete_tests::a_quick_flick_begins_where_it_was_pressed`

`src/detail.rs:1442`: The Envelopes tab looks for a point near the pointer's position when the drag is recognised, which is already several pixels from the press, while a point is only found within 7 px. Alt+drag picks its line segment (line 1386) the same way. Example: Press on an envelope point and flick the mouse 20 px sideways within one frame. `near(pos)` finds nothing, so a second point is added at the pointer and dragged, and the original point stays where it was.

**Fix:** Use the pointer's `press_origin()`, as the MPE editor does since #443.

### - [x] 1559. The clip panel's Legato button squashes notes to almost nothing in a clip with Loop off whose End marker lies past the loop's length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. Legato goes by where the clip ends, its End marker with Loop off
- **To verify:** `clippanel::edge_tests::legato_goes_to_the_end_marker`

`src/clippanel.rs:1009`: It takes `nc.length` as the clip's end, while such a clip plays on to its End marker. This is a separate copy of the mistake recorded for Span's Legato in transform.rs (#1540). Example: MIDI clip with Loop off, length 4 beats, End at 8, and one-beat notes at 0, 2, 5 and 7. Press Legato: the note at 7 has no next note, so its length becomes max(4 - 7, 0.0625) = 1/16 beat instead of 1 beat. With a last note at 3, it stops at beat 4 instead of 8.

**Fix:** Use `crate::model::clip_end(nc)`.

### - [x] 1560. The Auto Filter's Morph knob is dimmed and the Info View says it does nothing ("Only with the Morph filter type") while the Vowel type is on (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:00 UTC. Morph is drawn as working in the Vowel type too
- **To verify:** `effect_tests::morph_is_idle_only_where_it_does_nothing`

`src/device_modes.rs:46`: In Vowel, Morph picks the vowel (`vowel_formants(morph, f)` in fx.rs:614). `idle` only knows type 4. Example: Add an Auto Filter and set Filter Type to Vowel. Morph is drawn grey with "Does nothing right now: Only with the Morph filter type", yet turning it changes the vowel heard and the curve shown.

**Fix:** Do not call `morph` idle for type 9 either, and mention Vowel in the text.

### - [x] 1561. Letting go of a browser drag over the browser, the Info View or the History panel can still replace a Drum Kit pad that is scrolled out of sight beneath it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. Pads and chains take a drop only where they show
- **To verify:** `view_tests::nothing_is_dropped_on_a_pad_or_chain_out_of_sight`

`src/kitview.rs:218`: The drop test only asks whether the pointer is inside the pad's rectangle, not whether that part of the pad shows. The rack's chain has the same mistake (rackview.rs:502), where a device is added to the chain. Example: With Full-Height Browser on and a kit's Chain List and Pad Panel open, scroll the Device View right until the pads lie under the browser. Drag a sample from the browser, change your mind and let go over the browser at the height of the Device View. The hidden pad there gets the sample in place of its own.

**Fix:** Test the pointer against the rectangle intersected with `ui.clip_rect()`, or use `ui.rect_contains_pointer`.

### - [x] 1562. In the light themes, what is typed into a control bar number (tempo, position and so on) can hardly be read (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. Drawn as #1494's
- **To verify:** `view_tests::what_is_missing_and_typed_reads_in_every_theme`

`src/controlbar.rs:280`: `type_in` draws fixed white text on `theme::g(20)`, which is a light grey in those themes. Example: Choose PhotoCraft Pro (Light) and type a tempo in the control bar. The digits are white on about (201,201,201), a contrast of about 1.7:1.

**Fix:** Use `theme::on_fill(theme::g(20))` or `g(255)`.

### - [x] 1563. For an Arrangement clip after a time signature change, the clip panel counts Start, End, Position and Length in bars of the Set's first signature, and shows that signature under Signature (line 534) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:43 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. A clip with no signature of its own counts in the one in force where it lies: the panel's fields, the note editor's lines and status, the clip envelopes' grid, MPE and the note tools
- **To verify:** `bars_tests::a_clip_past_a_signature_change_counts_in_that_one`

`src/clippanel.rs:313`: `clip_bar_len` ignores where the clip lies, although `run_note_tool` in the same file (lines 156-159) uses the signature in force there. The note editor's bar lines and status line have the same mistake (detail.rs:2007 and 2835). Example: A Set starts in 4/4 and changes to 3/4 at bar 9. Select a 3-beat clip at bar 9 with no signature of its own: the panel shows 4/4 and a length of 0.3.0 instead of 3/4 and 1.0.0. Dragging a bar field moves it by 4 beats, and the editor's bar lines miss the ruler's.

**Fix:** Use one helper that gives the clip's own signature, else the one at its place in the Arrangement.
