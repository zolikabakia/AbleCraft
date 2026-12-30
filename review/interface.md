# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(46).md`](../ISSUES(46).md).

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

### - [x] 1266. A hosted plug-in's sound can be lost or reset when its track or device is deleted and brought back with Undo, or when it is duplicated or copied (High)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** Delete, Undo, Copy, Duplicate on device, track and return and the default track are right, and both tests fail with each taken out. But Duplicate Chain in a rack (src/rackview.rs:316-324) copies the chain without `take_patches`: run through the menu, the copy got an old patch ("patch 2") while the original kept "mine". To fix: call `self.take_patches(c.devices.iter_mut())` on the copy before `renew_device_ids`, and add this case to `copies_of_a_plug_in_have_its_patch`.
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:47 UTC. Before a Set without a running plug-in goes to the engine, its patch goes into every step of the history that has it (`keep_leaving_patches`: every delete, Undo and Redo); Duplicate, the clipboard, Save as Default Track and Save as Default Preset take the patch as it is now (`take_patches`). #1046 and #1090 added the patch to single commands and missed the others; the first part now sits where every edit reaches the engine. 2026-12-30 23:37 UTC: After the validation: Duplicate Chain takes the plug-ins' patches as they are now. A copy made inside a Set goes through one of two functions, `own_devices` (devices, a chain) and `own_track` (a track, a return), which take the patches and give the new ids together; Duplicate on a track, a group and a return use them too. Every other command that copies devices was looked through: Extract Chain, Group, Ungroup and moves keep the running plug-in, and scripts use the same commands
- **To verify:** `patch_tests::copies_of_a_plug_in_have_its_patch` (through the rack's menu, also with the plug-in in a rack inside the chain, a group's Duplicate, a script), `every_copy_of_devices_is_made_where_the_patch_is_taken` (fails when a new place copies devices by itself)

`src/app.rs:2797`: The Set in memory holds only an old copy of the plug-in's own patch, or none, because only saving a file (in a throwaway copy), Freeze, renders and Save Preset fetch the current one. #1046 and #1090 fixed those cases, but not delete_track, delete_picked_device (3471), duplicate_track (2836), set_clipboard's callers, or Cut and Copy in the device menu (src/detail.rs:641). Example: Load a VST3 synth, choose a patch in its own window that its parameters do not fully describe, then delete the track and press Undo: the new plug-in instance starts from the old or missing state, and the patch is gone. Duplicate Track gives a copy with the wrong sound in the same way.

**Fix:** Call keep_hosted_states() before a hosted plug-in is removed, duplicated or copied.

### - [x] 1272. Capture MIDI gets wrong note times when the tempo changes while the transport is stopped. idle_clock multiplies all the time since AbleCraft started by the current tempo, so a small tempo change shifts every later stamp by many beats (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The code is right: run 3 s after the process began, the same steps pass with the fix and fail with stamps in beats again. But the named test, run on its own, still passes with the fix out, because the clock has only just started and scaling a time near 0 changes nothing (src/recording_tests.rs:346; it adds its hour to the stamps by hand). To fix: let the test's clock itself start far from 0, for instance a test-only offset in `idle_secs`, instead of adding to `capture_buf`.
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Capture MIDI remembers keys in seconds and turns them into beats once, at the tempo of the moment of capture; keys played while the Set runs keep their beat. 2026-12-30 23:37 UTC: After the validation: the code is as it was; the test's own clock now starts an hour in (`TEST_IDLE_SECS`), so it fails with the fix out also when run on its own, which was tried
- **To verify:** `cargo test capture_midi_survives_a_tempo_change` alone, with stamps in beats again: it fails

`src/app.rs:2475`: Example: After an hour open, play a phrase and change the tempo from 120 to 119 in the middle: later stamps jump back 60 beats, so Capture gets notes with negative or huge lengths in the wrong order.

**Fix:** Stamp in seconds and convert to beats once, when capturing.

### - [x] 1282. After a time signature change, clips, selections and the loop can snap to places beside the drawn bar lines. snap rounds to multiples of the grid counted from beat 0, while the bar lines (501-512) restart at each signature change (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** Dragged clips and selections, automation points and the insert marker are right, and the test fails with each taken out. Still beside the bar lines (4/4 to 3/4 at beat 4, 1-bar grid, lines at 4, 7, 10): Shift+Right from 4 selects 4-8, Right moves the selected bar 4-7 to 8-11 (src/app.rs:6795-6822, steps by the plain grid), and a double-click at 7.5 makes a clip at 4 instead of 7 (src/arrange.rs:615, floors to multiples of the grid). To fix: use `grid_lines(g).step(..)` for the selection's edges and start, and the grid line at or before the pointer for the new clip.
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:20 UTC. What is snapped in the Arrangement (clips, selections, markers, loop, automation points, the insert marker by the arrow keys) lands on the grid lines as they are drawn: they start again at every bar line, and a grid of bars follows each signature's bars (`Song::grid_lines`). 2026-12-30 23:37 UTC: After the validation: Shift and the arrow keys on a time selection, the arrow keys moving one, and a double-click making a clip (its start and its length) follow the lines drawn after a time signature change. So do the other places that multiplied a step: Insert Empty MIDI Clip (menu and command), the loop brace's ends when dragged as near each other as they go, a control surface's Rewind and Forward, Add Locator, Copy to Arrangement, and recording into the Arrangement (where a new clip starts, how long it is, how it grows, record quantization)
- **To verify:** `what_is_put_on_the_timeline_follows_the_bar_lines` (arrange.rs), `recorded_clips_follow_the_bar_lines` (recording_tests.rs); each of the 16 places was taken out on its own and its test failed

`src/arrange.rs:409`: Example: A 4/4 Set changes to 3/4 after one bar, with a 1-bar grid: bar lines are drawn at 4, 7 and 10, but a dragged clip snaps to 4, 8 and 12.

**Fix:** Snap relative to the start of the bar that holds the beat, using song.bar_info, and use the same function in auto_lane_ui (2272).

### - [ ] 1286. The Automation Arm button does nothing (Medium)

- **Status:** Fixed in part
- **Validation 2026-12-30 (separate reviewer), partial:** Writing works for tracks, a group, returns and Main, one undo step a move, stopping in a move gives the lane back, nothing goes into the Set's file, and the five tests fail with their parts out. But let go after the lane's last point, the lane does not go on as it was, against the manual and the hint: with one point 0.2 at beat 0, a move from beat 4 to 5.2 left 0.855 for the rest of the song, and the same with a move round a loop (src/ride.rs `Ride::lane`, `next` is None). To fix: when the old lane has points but none after the place, still add `point(self.at, l.value_after(self.at))` for a move that is no jump. Also a move begun less than 1/16 beat before the loop's end counts as a jump at the wrap and is written on past the loop to the next point; pass `looped` so it does not.
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:52 UTC. New `src/ride.rs`: with Automation Arm on and the timeline playing, a volume or pan moved in the mixer, in a track header, on Main, by a mapped control or a control surface is written into its lane from where the move starts, held still where the hand is still and round the loop; once let go the lane goes on as it was. A move and its points are one undo step. Nothing is written on a track a session clip took over. The button is off when AbleCraft starts now: lit, every level set while listening would be written into the song. The manual says all this (The Window, Arrangement View, Recording)
- **To verify:** `a_fader_moved_while_playing_is_written_into_its_lane`, `a_move_goes_over_a_lane_and_the_lane_goes_on`, `a_mapped_knob_writes_its_moves`, `a_held_fader_is_heard_and_goes_round_the_loop`, `nothing_is_written_when_the_timeline_isnt_what_plays` (ride.rs: the drawn button, faders and knobs)

`src/controlbar.rs:718`: Its hint says that with it on, moving a track's volume or pan during playback writes automation points, but clicking only flips `auto_arm`, which no other code reads, and no code records fader moves into a lane. Example: Leave Automation Arm lit (it is on by default), play the arrangement and ride a track's fader. No point is written to its lane, and the moves are not in the song on the next playback.

**Fix:** Write points from the mixer's volume and pan changes while playing with it on, or remove the button and its line in `docs/02-interface.md`.
