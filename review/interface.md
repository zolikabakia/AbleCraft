# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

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

### - [ ] 1731. Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise) (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/arrange.rs:402`: Alt pressed while a trackpad scroll coasts now stops the scroll dead, and Shift turns it sideways: the wheel events keep the modifiers the scroll began with, but the Arrangement also reads the live Alt and Shift keys. docs/TRY-OUTS.md CL 3 promises that it goes on scrolling and does not change direction, so that try-out will fail for two of its three keys (Ctrl is right). The piano roll (src/detail.rs), widgets::sideways and grainview read the live Shift the same way (by reading). Example: Harness probe: trackpad scroll, then ten Momentum events of 10 points each. No key: y 340 to 440. Ctrl: the same, no zoom. Alt: y stays 340 and no height changes. Shift: y stays 340, x 20 to 25.6. By reading, before the update Alt changed the track's height here and Shift already turned it sideways.

**Fix:** Take Alt and Shift from the wheel events' own modifiers, as CraftLibs' changelog says, or correct the CL 3 row.

### - [ ] 1746. Some controls drawn once per row still have one name for all: a rack's Chain Activator and Chain Solo (201), the clip panel's Section Title and Section Fold (src/clippanel.rs 276), a kit chain's Choke (src/kitview.rs 360) and the Arrangement's Fold Group (src/arrange.rs 2697) (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/rackview.rs:189`: Example: With a screen reader on, go through a rack of four chains: it says Chain Activator and Chain Solo four times, never whose.

**Fix:** Name each with what it belongs to, as #1646 did for the others.

### - [x] 1767. Two plug-ins can still have the same name in the browser, though the doc comment on `plugin_labels` says copies can be told apart (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Each plug-in of one name is told apart by the first of folder, version, short id, whole id and path that only it has
- **To verify:** `plugins::label_tests::same_named_plug_ins_can_be_told_apart`

`src/plugins.rs:400`: When name, format and folder name are shared, the version is used without checking that it differs, and the id is used only when there is no version. Example: Two different VST3 plug-ins both called 'Comp', version 1.0.0, sit in the system and the per-user folder, both named 'VST3'. Both show as 'Comp (VST3, v1.0.0)', and the person can't tell which one they are adding.

**Fix:** Use the version only when no other entry in that group has it, else fall back to the id part.

### - [ ] 1810. Automation Mode can stay switched on with no automation lane showing (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/actions.rs:67`: `automation_mode` only asks whether `auto_show` is empty, and deleting a track leaves its id in there. Example: Show the automation lane of one track, then delete that track. The Automation Mode button and the View menu still show it as on although no lane is visible. Pressing A then seems to do nothing, as it only clears the leftover id, and a second press is needed to show the lanes.

**Fix:** Count only ids of tracks that are in the Set, in `automation_mode` and in `toggle_automation_mode`; keep the id itself so Undo still brings the lane back.

### - [x] 1813. Pressing Stop (Space, a mapped key, a control surface, MIDI clock Stop or Network Sync) while recording audio into a Session slot starts playback again at once (High)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 07:12 UTC. A slot's take ending asks the engine itself whether the song plays, not the screen's copy a frame old, before it launches its clip; the slot's record button asks it too. Looked at every caller (the tick, the slot's button, Stop, Stop All Clips, closing and another Set, a changed output rate): none asks the screen's copy any more
- **To verify:** `app::recording_tests::stop_ends_a_slot_take_and_the_song` (Space, the Stop button, a mapped key, a control surface, the audio engine off, MIDI clock Stop, Network Sync, another Set; and the takes that end while the song plays on: the slot's button, disarming, the track's Stop, Stop All Clips)

`src/app.rs:7846`: Since #1618, `audio_input_tick` ends the take on the engine's own `playing`, but `place_slot_take` (line 8015) still asks the screen's copy `self.rv.playing`, which is a frame old. Its `launch_clip` then restarts the stopped transport. Example: Arm an audio track, record into an empty slot, then press Space. In that frame `read_engine` has set rv.playing = true, `handle_keys` stops the engine, and `audio_input_tick` sees playing == false and calls `finish_slot_take`. `place_slot_take` sees rv.playing == true and calls `launch_clip`, whose `start_if_stopped` calls `play()`. The song plays on with the new clip instead of stopping. `finish_recording` avoids this by setting rv.playing = false itself. The on-screen Stop button is not affected, because it is drawn after the tick.

**Fix:** Have `place_slot_take` read `self.engine.lock().playing` (or pass it in), and extend `a_slot_take_outlasts_a_late_screen` to record real frames and check that the transport stays stopped.

### - [x] 1814. After Freeze, Flatten or Bounce Track in Place, a track's Pan knob and Pan automation do nothing in the whole Arrangement if just one of its clips had a Pan envelope (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The frozen or bounced track's clip is cut where a clip with a Pan, Send or panner envelope begins and ends, so beside those clips the track's own pan and sends count. Consolidate makes one clip and is unchanged
- **To verify:** `app::song_edit_tests::a_frozen_tracks_pan_still_works`

`src/app.rs:6237`: Since #1608, `freeze_track` keeps AutoTarget::Pan through `heard_envelopes`. That also writes the track's current pan into every gap and every clip without the envelope, and the rendered clip's envelope overrides the knob and the lane. Example: A track has ten Arrangement clips and one of them has a Pan envelope. Freeze it, or Flatten it for good, then turn Pan or draw Pan automation. The single rendered clip carries a Pan envelope from beat 0 to the end, and the engine takes the clip envelope first, so nothing is heard to change, even in bars where no clip had an envelope. Before the change the knob worked. Sends have done the same since #1049.

**Fix:** Keep the pan envelope only over the parts that had one (for example one rendered clip per stretch), or write those parts into the track's Pan lane.

### - [x] 1815. A recording that couldn't be written to disk can be lost for good when its clip is on the clipboard (High)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 07:12 UTC. A recording without a file stays kept when another Set opens as long as the clipboard names it, and once written it is renamed on the clipboard (a clip, a track, tracks, copied time, a device) and in a running script's copy of the Set too. Saving and closing count the recordings this Set or its undo steps name, so a new Set doesn't ask for one only the clipboard has, and asks once it is pasted
- **To verify:** `app::recording_tests::a_copied_take_without_a_file_is_not_lost`, `app::interface_tests::a_take_with_no_file_goes_with_its_set`, `app::files_tests::a_copy_says_what_has_no_file`

`src/app.rs:4961`: Since #1613, `replace_song` clears `unsaved_takes`, but the clipboard outlives the Set and still holds a clip naming that unwritten file. `write_unsaved_takes` (line 5508) has the same gap: when a take lands in another folder it renames the path in the Set and its undo steps, not in the clipboard. Example: The disk is full, so a take stays only in memory. Copy its clip, choose File > New without saving, then paste and save. Nothing warns, because `unsaved_takes` is empty, but the clip names a file that was never written, so it is missing when the Set is reopened. Likewise in one Set: cut the clip, let the retry every 30 seconds write the take to AbleCraft's own folder, then paste. The pasted clip names the old path.

**Fix:** Keep the takes the clipboard names when another Set opens, and rename the clipboard's paths too.

### - [x] 1816. With Automation Arm on and Delay Compensation waiting, a fader or pan held over the loop's end jumps back to its old value at the start of each pass (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. A control held over the loop's end is written at the loop's start a quarter beat before the end, in time for the engine, and stays only until what is heard has gone round too; let go before, nothing is left there
- **To verify:** `ride::tests::a_held_fader_stays_down_round_the_loop` (no wait, 200 ms, and let go within it)

`src/ride.rs:167`: Since #1578 `ride_frame` carries the move over the loop only when the place heard wraps. The engine wraps earlier by the whole wait and reads the lane, which still has its old values at the loop's start. Example: Plug-ins add 200 ms of delay, the loop is bars 1 to 4, and a fader is pulled down in bar 3 and held. When the engine wraps to bar 1, the lane there is still the one from before the move, so about 200 ms of sound is rendered at the old, louder level. Only then does `ride_frame` see the heard place wrap and write the held value. Before the change this gap was about one screen frame.

**Fix:** Carry the value to the loop's start as soon as the engine's own beat wraps, or have the engine hold the control's value while a move goes on.

### - [ ] 1817. Grouping a device into a rack while Hot-Swap is on makes the next preset land in the wrong place, and for an instrument it replaces the whole new rack (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/app.rs:4129`: `hot_swap_with` finds the device with `Song::chain_place`, which looks only at the tracks' own chains. Inside a rack it is not found, so Hot-Swap ends silently and `add_item` goes on to `place_device`. This is what #1717 fixed for moved tracks. Example: Press Q on a synth, group it (title menu > Group), then double-click another synth preset in the browser. `chain_place` returns None and `hot_swap_with` returns false. `Track::put_device` then removes every instrument on the track, the rack holding the synth included, along with its automation. For an effect, the preset is added at the end of the chain and the device being swapped stays.

**Fix:** End Hot-Swap when its device is grouped, or swap it inside the rack; if the device isn't in a chain, say so and add nothing.

### - [ ] 1818. Double-clicking in the note editor can put a second note of the same pitch on top of one already in that grid step (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/detail.rs:2179`: The new note starts at the step's beginning, wherever in the step the click was, and nothing checks for a note there. #1719 added `note_in_step` for Draw Mode only. Example: With a 1/4 grid, a C3 note 1/16 long starts on beat 1. Double-click the empty part of that step on the C3 row. A 1/4 C3 is added at beat 1 over the short one: two notes of one pitch start together, the note plays doubled, and deleting one leaves the other.

**Fix:** Use the same check here and add nothing when the step already has a note of that pitch.

### - [ ] 1819. Dragging a note's left edge earlier can run it over the note before it on the same pitch (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/detail.rs:2628`: `Drag::NoteResize` stops a right edge at the next note of that pitch, but `Drag::NoteStart` only keeps the start above 0 and before the note's own end. Example: Two C3 notes lie at beats 0-1 and 2-3. Drag the second note's left edge to beat 0. It now covers 0-3 on top of the first note, so the same pitch is triggered twice at once and the overlap is hard to see. Dragging the first note's right edge the other way is stopped at beat 2.

**Fix:** Also stop the new start at the end of the nearest earlier note of the same pitch.

### - [ ] 1820. With Network Sync on, Session Record from a stopped transport can leave the Arrangement out of step with the other copies (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/app.rs:2812`: `session_record` launches the clip, which already starts the transport and lines it up with the session. It then sees the old `self.rv.playing` and calls `self.play()`, which puts `rt.beat` back to the insert marker without moving the clock. Example: Another copy is playing, half a bar into its bar. Press Session Record here while stopped. `Rt::play` moves both beat and clock back by the wait so the bars meet. `App::play` then sets beat = start_marker, and the second `Rt::play` does nothing because it is already playing. The Arrangement and its automation run ahead of the session clips and the other copy by that wait until the next stop.

**Fix:** Ask the engine's own `playing` after the launch, or drop the second `play()`.

### - [ ] 1821. A clip, locator, loop brace or time selection being dragged in the Arrangement can jump to the start of the song when the pointer leaves the window (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/arrange.rs:674`: `pointer_beat` falls back to 0.0 when `hover_pos()` is None, and egui clears that on PointerGone even with the button held. `AutoPoint` is guarded against this; ArrMove, LocatorMove, LoopMove, TimeSel, RangeMove and a fade already moving are not. Example: On a system that reports the pointer leaving during a drag (X11 is the likely one), drag a clip at bar 20 out past the window's edge. In that frame pointer_beat = 0, so the clip goes to beat 0 with its automation. If the button is let go before another move event arrives, it lands there and `land_arr_clip` cuts away what was at the start of the song.

**Fix:** Use `interact_pos()` (kept after PointerGone), or skip the frame when there is no position. Check on Linux and macOS which systems send the leave event during a drag.

### - [x] 1822. While the song plays with Delay Compensation, Next Locator can skip the locator about to be heard, and Previous Locator can go to one not heard yet (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Next and Previous Locator count from what is heard, and from the place of a jump just made until that is heard
- **To verify:** `app::interface_tests::locators_are_counted_from_what_is_heard`

`src/app.rs:6171`: Since #1578 `locator_beat` sets locators at the place heard (`rv.heard()`), but `jump_locator` still measures from the transport's own place, which is ahead by the wait. Example: Plug-ins add 200 ms of delay, the tempo is 120 BPM and a locator is at beat 16. At the moment beat 15.8 is heard, the transport is at 16.2. Next Locator jumps to the one after beat 16, and Previous Locator jumps forward to beat 16 as heard.

**Fix:** Use `self.rv.heard().0` in `jump_locator` while playing.

### - [ ] 1823. A quick drag across a take lane comps from the wrong place: it starts where the pointer had got to when the drag was recognised, not where the mouse went down (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:38 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/arrange.rs:1823`: #1558 fixed this for time selections and automation with `press_origin()`, but not here. The note editor's selection rectangle (src/detail.rs:2141) and the piano keys' note selection (src/detail.rs:2293, whose comment says "from its first key") have the same mistake. Example: Press on a take at bar 5 and flick quickly to bar 9. If the pointer is already at bar 7 in the frame where egui reports the drag, only bars 7 to 9 are comped into the track, and bars 5 to 7 keep the old take. In the note editor, the same flick draws a selection rectangle that misses the notes near the press.

**Fix:** Start each from `press_origin()`, falling back to `interact_pointer_pos()`.

### - [x] 1835. In the browser's Samples list a file can appear twice, and the Down arrow then sticks on it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Samples lists each file once, by its path, however many of the added folders it is in
- **To verify:** `app::interface_tests::samples_are_listed_once_and_told_apart`

`src/browser.rs:933`: `rows_for` adds files from every added folder but checks only against `sample_files`, not paths it has already added, so overlapping folders repeat them. The Drums list (lines 824 and 834) has the same duplicates, from before this change. Example: Add D:\Sounds and D:\Sounds\Drums as Places and open Samples. Each file in Drums has two rows with the same `row_key`, so both look picked. Down goes to the twin, then looks up the first matching position and returns to the twin, never getting past it.

**Fix:** Keep a `seen` set of paths while building both lists, as All does.

### - [x] 1836. Fit to Scale can delete a note you hear because a switched-off note is in its way (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. A switched-off note gives way to one that sounds where both land on one place: Fit to Scale, Add Interval and the other moves that go through the same function
- **To verify:** `app::panel_tests::a_switched_off_note_makes_way`

`src/clippanel.rs:1492`: `fit_to_scale` removes a moved note that lands on any note with the same pitch and start, and doesn't check whether that note is switched off. Snap Notes to Scale (`src/app.rs` 2877) uses the same code, and Add Interval (line 1509) skips copies in the same way. Example: In C major a clip has a switched-off C3 and a sounding C#3 at the same start. Fit to Scale moves C#3 to C3, finds the switched-off note there and deletes the sounding one. That beat is now silent.

**Fix:** Let only notes that are on block a moved note that is on, and drop the switched-off one instead.

### - [x] 1837. A script that doesn't compile now shows its error in the dim colour instead of red (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. A "Not run" line is red
- **To verify:** `scripteditor::tests::a_refused_run_is_red_until_the_next_one`

`src/scripteditor.rs:327`: The status line is red only while `note` is none, but `script_go` (line 508) sets `note` to "Not run: ..." for every start error, compile errors included. Example: Type `local x =` and press Run. `script_start` stores the error, `script_go` then sets the note, and the red condition fails, so the message looks like ordinary status text.

**Fix:** Set the note only when `script_start` left no `result`, or draw a "Not run" note in red.

### - [x] 1838. The Script window can keep saying "Not run: ..." after an AI assistant's later run has worked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Every script that starts takes the last run's line away, whoever started it
- **To verify:** `scripteditor::tests::a_refused_run_is_red_until_the_next_one`

`src/scriptview.rs:273`: `script_start` clears `error` and `result` but not `note`, and the status line shows the note before the result. Example: The person presses Run and it is refused, which leaves a note. An assistant then runs the same script over MCP (line 756) without changing the text. It succeeds, but the window still shows the old refusal.

**Fix:** Clear `note` in `script_start` too.

### - [x] 1839. Samples from added folders show only their bare file name, so files with the same name in different folders can't be told apart (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. Files of one name in Samples and Drums are shown with their folder
- **To verify:** `app::interface_tests::samples_are_listed_once_and_told_apart`

`src/browser.rs:940`: The new rows in `rows_for` use `it.name`, while the sample folder's own files show their path within it. Example: A Place holds 808/Kick.wav and 909/Kick.wav. Samples lists two identical "Kick" rows with nothing to say which is which.

**Fix:** Show the path within the Place, at least when a name is shared.

### - [ ] 1840. A script just opened can be shown as failed, or as done, because of the script that was running before it (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/scriptview.rs:587`: `script_finish` writes its `result` and `error` whatever text is in the editor now, and `script_put` can replace the text during a run. Example: Run a long script, then pick an example from the menu while it runs. When the first script fails, "Failed: ..." appears under the example, which was never run.

**Fix:** When `run.version` differs from the document's version, name the script the outcome belongs to, or don't show it under the new one.

### - [ ] 1841. After Use It takes the assistant's version of a script, the old script's result and error still stand over the new text (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/scripteditor.rs:541`: `Ask::Beside` calls only `use_proposal()` and, unlike `script_put`, clears none of `result`, `error` and `note`. Example: A script fails, the assistant proposes a corrected version and the person clicks Use It. The window still says "Failed: ..." over the corrected text, which has not been run.

**Fix:** Clear those three there.

### - [ ] 1842. A short trackpad swipe over the tempo, the time signature or a position field in the control bar changes it by many steps (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/controlbar.rs:68`: `drag_steps` counts one whole step for every frame that has a wheel event, however small the movement. This change fixed the same fault in the chain and pad lists with `wheel_notches`, but not here. Example: With the pointer over the tempo, a light two-finger swipe sends small scroll events over about 30 frames. The tempo moves by about 30 BPM, where a mouse wheel notch moves it by 1.

**Fix:** Use `wheel_notches` in `drag_steps`.

### - [ ] 1843. Invert can leave two notes stacked on the same pitch and start (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/clippanel.rs:917`: It flips only the picked notes and doesn't check whether one lands on a note that wasn't picked. Example: A chord has C3, E3 and G3, with only C3 and E3 picked, and another unpicked C3 starts with them. Invert moves E3 to C3, on top of the unpicked C3, leaving a double that is hard to see.

**Fix:** After flipping, drop a moved note that lands on one already there, as Fit to Scale does.

### - [ ] 1844. Dragging Length down on a very short loop makes the loop longer (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/clippanel.rs:540`: The Loop Length field holds the result to at least 0.25 beat even when the loop is already shorter. The End field was fixed for this, but Length was not. Example: A clip has a loop of 0.125 beat. Dragging Length down one step works out to less than 0.25 and is raised to 0.25, so the loop doubles.

**Fix:** Use `0.25_f64.min(span)` as the lower limit.

### - [ ] 1845. Removing the folder that is open in the browser leaves its files listed with nothing picked in the sidebar (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/browser.rs:1359`: Remove from Places takes the folder out of the settings but leaves `browser_cat` on it. Remove in Sound Libraries (line 2133) and in Settings (`src/dialogs.rs` 748) do the same. Example: Open a Place, right-click it and choose Remove from Places. It leaves the sidebar, but the list goes on showing its files.

**Fix:** In one shared function, go to another section when the removed folder is the open one.

### - [ ] 1846. Grabbing an EQ band's handle a little off its centre makes the band jump as the drag starts (Medium)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/devview.rs:323`: The frequency and gain are set straight from the pointer, without the distance between the press and the handle's centre. The Auto Filter handle (line 377) and the sample view's flags (`src/grainview.rs` 309) do the same. Example: Press about 6 px to the right of a band's dot and drag straight up to change only its gain. The frequency also moves by 6 px as soon as the drag begins.

**Fix:** Keep that distance from the press and take it off while dragging.

### - [ ] 1847. A new macro variation can get a name that is already in use (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/rackview.rs:388`: New names it from the number of variations plus one, which repeats after one has been deleted. Example: Store Variation 1 and Variation 2, delete Variation 1, then click New. The rack now has two called "Variation 2".

**Fix:** Use the first "Variation N" that isn't taken.

### - [ ] 1848. The Chorus sweep picture jumps while Rate is turned, and snaps back to its start when the sound stops (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/devview.rs:573`: Its phase is the app's running time multiplied by the current rate, so a small change of rate moves it a long way. Example: With AbleCraft open for 10 minutes, turning Rate from 1.0 to 1.1 Hz moves the phase by 60 cycles at once, so the picture flickers through the whole drag.

**Fix:** Add up the phase frame by frame, as the other LFO pictures do.

### - [ ] 1849. Slice can give the wrong reason when it does nothing (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/zoneview.rs:240`: Every result of one piece or none says "no hits found (try 1/16 or 1/8)", including a missing sample file or a beat size longer than the zone. Example: A zone's sample file has been moved away. Slicing it by 1/16 says no hits were found and suggests 1/16, which can't help.

**Fix:** Say that the sample is missing, or that the zone is shorter than one slice, in those cases.

### - [ ] 1850. Edit > Solo Track is greyed while a return track is selected, although the command works there (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/menus.rs:509`: The entry is enabled only for ordinary tracks (`track_sel`), but `solo_selected` solos returns too. This change corrected Duplicate and Delete for returns, but not Solo Track. Example: Select return A and open the Edit menu: Solo Track is grey. The command behind the entry, `edit.solo_track`, would solo the return.

**Fix:** Enable it for a selected return as well.

### - [ ] 1851. Samples may make the window slow with big sample folders (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/browser.rs:933`: The new loop builds a row for every sample in every added folder on each frame, searching each name for genre and key. This was not measured. Example: Add three Places of about 4,000 samples each and open Samples. About 12,000 rows are built on every drawn frame, even when nothing changed.

**Fix:** Time it with a few thousand samples and, if it shows, keep the rows until the folders change.

### - [ ] 1852. Settings can call the Autosaves folder "new" when it is really the usual one that couldn't be opened (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/dialogs.rs:720`: The new line shows whenever this run's autosaves go somewhere other than the chosen folder, and that is also so after AbleCraft fell back to its own folder at the start. Example: Autosaves are set to a USB drive that isn't plugged in when AbleCraft starts. Settings then says "The new Autosaves folder is used from the next start", though nothing was changed and the next start fails the same way without the drive.

**Fix:** Remember that the chosen folder failed to open, and say that here instead.

### - [ ] 1853. Several browser texts still say only WAV files work, though the lists show every audio format AbleCraft reads (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/browser.rs:945`: They are the empty Samples note, the empty folder note (line 1147) and the Sound Libraries window's text (line 2118). Example: Someone with a folder of FLAC files reads "WAV files and .ackit drum kits in these folders show up" and thinks the folder can't be used.

**Fix:** Say "audio files" in all three, as Current Project now does.

### - [ ] 1854. On a Mac the control bar shows the wrong shortcut keys (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/controlbar.rs:339`: Its right-click menu has "Ctrl+M" and "Ctrl+K" written in, while the main menus take the same shortcuts from `commands::keys`, which shows the Mac keys. Groove Pool (line 408), the two map buttons' hints (lines 1003 and 1021) and the launch quantization list also have them written in. Example: On macOS, right-click Play: the menu says Ctrl+M for Edit MIDI Map, while the Options menu shows the Command key for the same command.

**Fix:** Take them from `commands::keys`.

### - [ ] 1855. Export can say a short loop is "0 bars" long (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/dialogs.rs:1009`: The length is rounded to whole bars, so anything under half a bar becomes 0. Example: Set a one-beat loop in 4/4 and pick Loop region in Export. The Length row starts with "0 bars".

**Fix:** Show a part of a bar with a decimal, or show beats when it is under one bar.

### - [ ] 1856. When exactly one slice is left over, the message reads "the last 1 slices had no key left and are not there" (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/zoneview.rs:236`: The text in the slice button's code has only a plural form. Example: Slice a zone into one more piece than there are keys left. The status line shows the ungrammatical sentence.

**Fix:** Add wording for one slice.

### - [ ] 1857. In the MIDI Mappings window, the ✕ button's hover text says "Unmap this key" although it removes a MIDI control (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)

`src/dialogs.rs:101`: The key and MIDI lists share this one text. Example: Open MIDI Mappings with a knob mapped and hold the pointer over its ✕. The hint talks about a key.

**Fix:** Say "Unmap this control" for MIDI mappings.
