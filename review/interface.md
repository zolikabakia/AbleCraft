# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(114).md`](../ISSUES(114).md).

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

### - [x] 1731. Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise) (Low)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-02 (separate reviewer), partial:** Arrangement, Session View, mixer rows and note editor are right: `panel_tests::a_coasting_scroll_heeds_no_key` fails with each old reading put back (Alt and Shift in the Arrangement, Shift in the Session View, in `sideways` and in the note editor). Left: the sampler's waveform (src/grainview.rs:268 and 277) still asks for the Shift held now, which the finding names and the Fixed line says is gone. Pressing Shift while a scroll coasts no longer turns it, but a sideways scroll begun with Shift stops dead when Shift is let go while it coasts: measured, the view went 0.50 to 0.52 and stayed, against 0.54 with Shift held on. `a_coasting_scroll_doesnt_move_the_view` passes because it only asks that the view moved at all. Fix: take Shift from the wheel events' own modifiers (or go by wheel.x alone), and have the test ask for the same place whether Shift is held on or let go.
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)
- **Fixed:** 2027-01-01 12:28 UTC. Every view goes by the scroll itself, which carries the keys it began with, and none asks for the Shift, Alt or Ctrl held now: `widgets::sideways` (the lists and mixer rows), the Session View, the Arrangement (Alt is read from the scroll's own events), the note editor and the waveform. Looked at every place that reads the wheel.
- **Fixed again:** 2027-01-02 11:04 UTC. The waveform goes by the sideways scroll alone, as the other views do; no view asks for the Shift held now (searched src/ for the modifiers beside every read of the wheel)
- **To verify:** `panel_tests::a_coasting_scroll_heeds_no_key` (three views; begun without a key and a key pressed while it coasts, and the other way round), `grainview::wheel_zoom_tests::a_coasting_scroll_doesnt_move_the_view`; on a real trackpad: docs/TRY-OUTS.md, CL 3; for the last fix: `grainview::wheel_zoom_tests::a_coasting_scroll_doesnt_move_the_view`, which now wants the same place whether Shift is held on or let go

`src/arrange.rs:402`: Alt pressed while a trackpad scroll coasts now stops the scroll dead, and Shift turns it sideways: the wheel events keep the modifiers the scroll began with, but the Arrangement also reads the live Alt and Shift keys. docs/TRY-OUTS.md CL 3 promises that it goes on scrolling and does not change direction, so that try-out will fail for two of its three keys (Ctrl is right). The piano roll (src/detail.rs), widgets::sideways and grainview read the live Shift the same way (by reading). Example: Harness probe: trackpad scroll, then ten Momentum events of 10 points each. No key: y 340 to 440. Ctrl: the same, no zoom. Alt: y stays 340 and no height changes. Shift: y stays 340, x 20 to 25.6. By reading, before the update Alt changed the track's height here and Shift already turned it sideways.

**Fix:** Take Alt and Shift from the wheel events' own modifiers, as CraftLibs' changelog says, or correct the CL 3 row.

### - [x] 1892. With Show File Extensions off, files with one name but different kinds still look alike: `told_apart` compares names with their extensions, which are taken off afterwards (Low)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-02 (separate reviewer), broken:** The case named (Snare.wav and Snare.aif in two added folders) is right, and `app::interface_tests::samples_of_two_kinds_are_told_apart_without_extensions` fails with the fix out. But two kinds of one name in the same folder, as many sample packs have them, are now worse: with extensions off, Samples and Drums both list each with its whole path from the drive on, and the two rows still read alike (seen painted: `C:\...\A\Drums\zz Snare` twice; it was `zz Snare` twice). src/browser.rs, `told_apart`: the names can never differ, so the loop adds folders until there are none left. Fix: where rows of one folder differ only in their extension, show the extension on those rows (own_tags_and_name must leave it on) and count them with it in `reads`; add a folder with both kinds to the test.
- **Found:** 2027-01-02 08:24 UTC, commit `cd5dcca1f` (Validation of cycle 20, second round)
- **Fixed:** 2027-01-02 09:18 UTC. Rows are told apart by the names as they are shown: two samples that differ only in their extension, with extensions hidden, say their folders too
- **Fixed again:** 2027-01-02 11:04 UTC. Samples in one folder that differ only in their extension keep it, in every list (Samples, Drums, a folder's own list, the Set's folder, Favorites), and need no folder for each other; where another folder has the name too, they say theirs as well (`name_rows`, `told_apart`)
- **To verify:** `app::interface_tests::samples_of_two_kinds_are_told_apart_without_extensions`; for the last fix: `app::interface_tests::samples_of_two_kinds_are_told_apart_without_extensions`, now with a folder of both kinds, in four lists

`src/browser.rs:678`: Example: E\Snare.wav and F\Snare.aif in two added folders, extensions off: Samples and Drums list two rows named Snare.

**Fix:** Compare the names as they will be shown.

### - [x] 1904. On a Mac some texts outside the control bar still name Ctrl keys: the browser's search field, always in view (Search (Ctrl + F)), the assistant's notices and questions (Ctrl+Z, src/mcp_live.rs 51, 973-991, 2017), a script's Undo and Redo messages (src/scriptview.rs 453, 489) and the Other keys rows of Keyboard Shortcuts (src/dialogs.rs 1147-1149) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Every text that names keys goes through `commands::in_text` or `commands::keys`: the search field, the assistant's permission text, question and notice, a script's Undo and Redo messages, the Other keys rows. `in_text` now also turns the keys held for a click, the wheel or the arrows (⌘click), as those read the Mac's ⌘ in the code. Searched src/ for every text with Ctrl, Alt or Shift in it: the others are help texts (`App::hint`) and Help's lessons, which went through it already
- **To verify:** `app::panel_tests::on_a_mac_the_texts_name_its_keys`, `mcp_live::tests::a_double_click_allows_one_request_only` (the question), `scriptview::tests::a_script_is_told_the_computers_own_undo_keys`, `commands::tests::keys_in_a_text_are_the_computers_own`; on a Mac: docs/TRY-OUTS.md

`src/browser.rs:1484`: The Fixed line of #1854 says src/ was searched for them. Example: On macOS the search field says Ctrl + F while its own Info View text says Command F.

**Fix:** Put them through commands::in_text, and give it the spaced form or write the placeholder from commands::keys.

### - [x] 1905. Favorites keeps listing a file that has been deleted until a section is opened again: whether it is still there was asked every frame, and is now asked only when the list is made (came in with #1851; seen in a run) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. While Favorites is open its files are looked at every two seconds, less often where looking is slow (a network drive); one that is gone leaves the list, one that is back returns. A file from a kept folder list is looked at too as Favorites is made
- **To verify:** `browser::kept_list_tests::a_deleted_favorite_goes_by_itself`

`src/browser.rs:1320`: Example: Open Favorites with a sample in it, delete the sample in Explorer: the row stays until a section is opened.

**Fix:** Accept it and say so, or look again every few seconds while Favorites is open.

### - [x] 1906. Rows out of view are no longer in the accessibility tree, as only those in view are drawn (came in with #1851), and the arrow keys work only with the pointer over the browser (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Each row in view tells the accessibility tree which of how many it is. The arrow keys stay with the pointer over the browser on purpose: its rows take no key focus, so the keys go on working on the clip or notes being edited
- **To verify:** `browser::kept_list_tests::a_row_says_which_of_how_many_it_is`; with a screen reader: docs/TRY-OUTS.md

`src/browser.rs:2172`: Example: With a screen reader, only the rows in view can be reached; before, all of a section's rows were there.

**Fix:** Let the arrow keys work when the list has the focus, or tell the tree the row's place and how many there are.

### - [x] 1907. Other controls that each track has one of still share one name: in a Set of three tracks and two returns the two views gave 10 x Solo, 10 x Volume, 10 x Track Pan, 4 x Send A, 4 x Send B and 4 x Arm (the rest of what #1746 is about) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Solo, Arm, Volume, Track Pan, the sends, Monitor, Crossfade and the input and output choosers say their track in the mixer, and Solo, Arm, Track Activator, Monitor, the automation button and the choosers in the Arrangement's headers; a chain's controls say the chain, the level meters their track, and the stop squares of empty slots their scene. Looked for more with a Set that shows every part of both views: no name is left twice in either (the mixer under the Arrangement has the same controls as its headers)
- **To verify:** `app::panel_tests::no_two_controls_of_the_views_share_a_name`

`src/session.rs:2389`: Example: A screen reader says Solo, Solo, Solo along the mixer, never whose.

**Fix:** Name them with their track too.

### - [x] 1908. Invert and Fit to Scale drop notes that land on another without a word: the Fixed line of #1843 says the status line tells how many went, but nothing sets it (status empty after an Invert that dropped one), and the Fit to Scale command says only how many moved (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:38 UTC. Invert, and Fit to Scale by the button or the command, say how many notes landed on another and were removed; nothing when none did
- **To verify:** `app::panel_tests::inverting_doubles_no_note` and `app::panel_tests::fitting_to_the_scale_doubles_no_note`

`src/clippanel.rs:909`: Example: Invert two notes of a chord so that one lands on another: a note is gone and nothing says so.

**Fix:** Say how many went, or correct the line.

### - [x] 1913. A time selection dragged over several tracks shrinks to the track it began on while the pointer is outside the window, and stays so when the button is let go there (`hover` is None, so `over` falls back to the first track) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:11 UTC. The height the pointer was last at is kept while it is out of the window, as its beat is, so a time selection keeps the tracks it was over. It also shrank inside the window, over an automation or take lane (now the track they belong to) and above the first track (now the first). The same for a time range being moved, which fell back to its own tracks. Looked at the other drags of the Arrangement: a clip, a breakpoint and a fade stay where they were
- **To verify:** `app::panel_tests::a_time_selection_over_two_tracks_stays_so_outside_the_window`

`src/arrange.rs:1254`: Older than these fixes; #1821 is about the beat only. Example: Arrangement: drag a time selection from track 2 down to track 3, beats 4 to 8, and on out of the window: the selection covers only track 2, and Delete Time or Copy Time takes the wrong tracks.

**Fix:** Keep the last track the pointer was over as the last beat is kept.
