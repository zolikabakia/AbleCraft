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

### - [x] 1379. An Arrangement clip whose loop or start marker is not at 0 is drawn with other notes or audio than it plays (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), partial:** The code is right for notes, seams and waveforms, but the named test `app::bars_tests::an_arrangement_clip_is_drawn_as_it_plays` covers notes and seams only: with the audio half of the fix taken out (`heard` in `draw_clip_body_at`, src/arrange.rs:127, wrapping at the clip's whole length again) it still passes. A temporary test of the waveform (level per beat against `clip_pos`, clip lane and take lane) passes with the fix and fails without it. To finish: add that test to src/bars_tests.rs; it is ready in C:/Users/BKSN/AppData/Local/Temp/claude/s/340494432355/scratchpad/A16/probe.rs.
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. A clip in the Arrangement or a take lane is drawn through `clip_pos` and `ClipPasses` (its passes, worked out the same way), its seams where a pass ends; a clip without Loop is drawn to its End. The clip editors keep drawing the clip's own timeline 2026-12-31 04:49 UTC: The checker's test of the waveform is in
- **To verify:** `bars_tests::an_arrangement_clip_is_drawn_as_it_plays` (notes, seams) and `bars_tests::a_waveform_is_drawn_as_it_plays` (audio, in both kinds of lane)

`src/arrange.rs:128`: `draw_clip_body_at` (also used for take lanes) repeats the picture from beat 0 every `length` beats, and the loop seam lines (line 684) do the same and ignore the clip's offset, while the engine plays through `clip_pos`. Example: An 8-beat clip has its loop start at beat 4 and lies 16 beats long in the Arrangement. It plays beats 0-8, then 4-8 and 4-8 again, but the lane shows 0-8 twice with one seam at beat 8. The notes under the playhead are not the ones heard, and cuts made by eye land in the wrong place.

**Fix:** Map beats with `clip_pos` in the picture and place the seams where the loop really wraps.

### - [x] 1414. Export Audio's Length row counts every bar as long as the Set's first one and every second at the Set's own tempo, ignoring time signature changes and the tempo lane (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)
- **Fixed:** 2026-12-31 05:50 UTC. the Length row counts bars by the signature changes (`Song::bar_of`) and seconds by the tempo lane (`secs_between`)
- **To verify:** `app::view_tests::the_export_says_how_long_it_will_be` (whole song, loop, a signature change)

`src/dialogs.rs:1007`: Example: A Set at 120 BPM whose tempo lane drops to 60 from bar 9, 16 bars long: it exports 48 seconds, but the dialog says 32.0 s plus the tail. Found by reading, not tried.

**Fix:** Bars as Song::bar_of(e) - Song::bar_of(s), seconds as model::secs_between(song, s, e), worked out before export_opts is borrowed.

### - [x] 1415. The track status display counts a one-shot session clip's time left at the Set's own tempo, not the tempo it plays at (the tempo lane or a scene's tempo under way) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)
- **Fixed:** 2026-12-31 05:50 UTC. the time left is counted at the tempo it plays at (`App::tempo_now`, which the device view uses too)
- **To verify:** `app::view_tests::a_one_shots_time_left_is_at_the_playing_tempo`

`src/session.rs:405`: Example: The Set is at 120 BPM and the tempo lane stands at 60: a one-shot with 8 beats left shows 0:04 but plays for 8 seconds. Found by reading, not tried.

**Fix:** Use the running tempo (self.rv.tempo while playing), as detail.rs does for the devices.

### - [x] 1419. Reset to Defaults on a hosted plug-in with a saved default puts back only the controls it shows, not the patch the default holds since #1353, and says 'already there' when only the patch differs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 03:53 UTC, commit `79b99495` (Cycle 16 validation)
- **Fixed:** 2026-12-31 05:50 UTC. a plug-in's Reset compares and takes over the whole patch of the saved default. The patch has a number (`Device::patch_no`, left out of the file while 0): the running plug-in loads the Set's patch when it runs with another number, so Undo and Redo bring back the right one. The device menu, the title bar's button and the assistants' tool take the running patch first
- **To verify:** `app::patch_tests::reset_brings_back_the_saved_patch` (the menu, Undo, Redo, the assistant's tool)

`src/library.rs:626`: Example: By reading, not run: save a plug-in's default, change something in its own window that is no shown control, choose Reset to Defaults. The sound stays changed, though a new copy of the plug-in starts with the saved patch.

**Fix:** For a hosted plug-in, compare and take over fresh.state too, and load it into the running plug-in; or name in the message that only the controls went back.

### - [x] 1465. A MIDI clip with Loop off and a Start marker past 0 goes silent before its end after its right edge is dragged in the Arrangement (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. The drag counts from the Start marker
- **To verify:** `time_selection_tests::a_resized_clip_plays_to_its_blocks_end` (the edge dragged with the mouse; with a split's offset and an End marker too)

`src/arrange.rs:1092`: The resize sets the clip's length to `ac.offset + nl` and leaves out the start marker, although playback begins at that marker. Example: Loop off, Start marker at beat 2, right edge dragged so the clip is 8 beats long. The clip's length becomes 8, playback runs from beat 2 to beat 8, and the last 2 beats of the block are silent.

**Fix:** Pass `start marker + ac.offset + nl` to `set_clip_len`, as `record_into` does.

### - [x] 1466. Notes recorded over a non-looping Arrangement clip past its End marker are stored but never heard (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. The clip is made longer when the note passes `clip_end`, its End marker with it, its loop's length never shorter
- **To verify:** `recording_tests::a_note_recorded_past_the_end_marker_is_heard` (played on a key)

`src/app.rs:245`: `record_into` only grows the clip when the note passes `length`, while playback stops at the End marker (`clip_end`). Example: Clip 8 beats long, Loop off, End marker at beat 4. Record a note at beat 6: it passes the `start + len > length` check without growing anything, and the clip still stops at beat 4 on playback.

**Fix:** Compare with `clip_end(&a.clip)` and move the End marker to take in the new note.

### - [x] 1467. Freezing or bouncing in place a MIDI track whose Monitor is In makes it play the sound card's input (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. A MIDI track that becomes an audio track by Freeze or Bounce gets Monitor Auto; Unfreeze puts its own back. An audio track keeps its Monitor
- **To verify:** `picks_tests::a_rendered_midi_track_opens_no_input`

`src/app.rs:6185`: The track becomes an audio track with an empty input (Ext. In) and keeps `monitor == 0`, so `audio_input_tick` opens the input and the engine mixes it into the track. Example: MIDI track, input All Ins, Monitor In, a microphone connected. Freeze Track: the live microphone is heard through the frozen track, with possible feedback.

**Fix:** Set Monitor to Auto on the rendered track, as `add_item` does when it converts one, and put the old setting back at Unfreeze.

### - [x] 1468. With EXT sync on, a MIDI Continue starts from the insert marker instead of where playback stopped (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. MIDI Continue does what Continue Playback does: on from where it stopped, from a Song Position sent since, or from an insert marker put elsewhere since
- **To verify:** `app::view_tests::continue_goes_on_where_it_stopped`

`src/app.rs:7095`: `follow_clock` calls `play()`, which always sets the beat to `start_marker`. Example: The hardware sends Start, plays to bar 9, sends Stop, then Continue without a Song Position message. The hardware goes on at bar 9 while AbleCraft jumps back to its insert marker.

**Fix:** Go on from `stopped_at` when there is one, as Continue Playback (Shift+Space) does.

### - [x] 1469. A key or MIDI mapping to a device's control or on/off switch stops working once the device is grouped into a rack (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. one way to find a device by its id at any depth, `Song::find_device` and `find_device_mut`: a mapping's knob, its switch, its value from a controller and its name in the list use it, and so do the plug-in windows and the file dialogs. Looked for other places that search the tracks' own devices by id: none left. The controls and switches shown in a rack can be mapped there
- **To verify:** `app::view_tests::mappings_find_a_device_in_a_rack` (knob, key, switch, names, the spots in the rack)

`src/app.rs:7042`: `run_mapping_in` looks only through each track's top-level `devices`, and so do `set_mapping_value_on` (line 7840) and `describe_target` (line 7875). Example: Map a knob to a Saturator's Drive, then press Ctrl+G on the Saturator. Its id is unchanged but it now sits in a rack chain: the knob does nothing and the mapping list no longer finds the device.

**Fix:** Search inside racks too, in all three places.

### - [x] 1470. Capture MIDI spaces the notes wrongly when they were played along with a tempo lane that differs from the Set's tempo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. notes played along with the song are spaced by the beats it went on, round its loop too; where it jumped or stood still, by the clock at the tempo it had there
- **To verify:** `app::view_tests::capture_spaces_the_notes_as_the_song_went` (a tempo lane, the loop, a jump)

`src/app.rs:2621`: Every time in seconds is turned into beats with `self.song.tempo`, not the tempo that was playing. Example: Set tempo 120, tempo lane at 60. Play quarter notes along with the song and press Capture MIDI: the notes come out 2 beats apart instead of 1.

**Fix:** For notes played while the transport ran, use the song beats already kept in `capture_buf`, or convert with the playing tempo.

### - [x] 1471. Changes made to a Surround Panner while its track is frozen are lost without a word at Unfreeze (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. Unfreeze (now `Track::unfreeze`) keeps the Surround Panner's settings and lanes as they are, and one taken off stays off
- **To verify:** `picks_tests::a_panner_moved_while_frozen_stays_moved`

`src/app.rs:6605`: The panner stays live and editable on a frozen track, but `unfreeze_track` puts back all the old devices and all the old device automation. Example: 5.1 Set, freeze a track with a Surround Panner, move the panner to the rear and hear it there, then unfreeze. The panner jumps back to where it was before the freeze.

**Fix:** Carry the kept panner's settings and lanes over to the restored panner.

### - [x] 1472. Paste Bounced Audio pastes silence when a MIDI clip's track was frozen after the clip was copied (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. A clip copied before the freeze is rendered through the frozen track's kept original; one copied from the frozen track as it is. After Flatten a MIDI clip is refused, with the reason
- **To verify:** `picks_tests::a_copied_clip_is_bounced_through_the_devices_it_had`

`src/app.rs:6341`: The clip is rendered through the track as it is now: an audio track without its instrument. Example: Copy a MIDI clip, freeze its track, pick an audio track and choose Paste Bounced Audio. An empty-sounding audio clip is pasted with no message.

**Fix:** Render through the frozen track's kept original (`frozen`), or refuse and say why.

### - [x] 1473. A locator set during a count-in at the song's start lands before beat 0, where it can't be seen or reached (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. a locator set in a count-in goes to beat 0, by Set and by Add Locator (`App::locator_beat`)
- **To verify:** `app::view_tests::a_locator_in_the_count_in_is_at_the_start` (both)

`src/app.rs:6688`: The playhead's beat is negative then, and `set_or_delete_locator` stores it as it is; `add_locator` (line 5995) does the same. Example: Insert marker at bar 1, one bar of count-in, Record on. Press Set during the count-in: a locator is saved at about beat -2, left of the timeline.

**Fix:** Clamp the beat to 0 in both.

### - [x] 1474. A plain click on one of several Ctrl+clicked Arrangement clips doesn't pick that clip alone, although the comment at line 767 says it does (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:26 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. a click picks the clip alone; a drag of one of several still moves them all
- **To verify:** `app::view_tests::a_plain_click_picks_one_clip`

`src/arrange.rs:792`: The picks are only cleared when the clicked clip isn't among them, a rule that only a drag of the whole group needs. Example: Ctrl+click clips A, B and C, then click A on its own to work on it alone and press Delete. All three clips are deleted.

**Fix:** On a plain click always clear the other picks, and keep them only when a drag starts.

### - [x] 1475. Adding an instrument to a rack chain that already holds devices puts it last: an instrument already there goes silent, and effects already there stop doing anything (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. a rack's chain takes devices by the rule tracks have (`Device::put_in_chain`, `place_in_chain` shared with `Track::put_device`): an instrument takes the place of the one there, before the audio effects. Macros stay on their devices; lanes, envelopes and modulators aimed at a device replaced in a rack or taken out of it go with it
- **To verify:** `app::view_tests::an_instrument_goes_in_its_place_in_a_chain` (Add Device, and dropped from the browser)

`src/rackview.rs:495`: This happens with Add Device and with a drop from the browser (line 515). Example: A chain holds a synth and Room Reverb. Pick another synth from Add Device: it is inserted at `c.devices.len()`, after the reverb. The comment in `extract_chain` (line 709) says that with two instruments in a row only the last is heard, so the first synth is lost and the new one plays without the reverb.

**Fix:** Use the rule tracks use (`Track::put_device`): the new instrument replaces the old one and sits after the MIDI effects, before the audio effects.

### - [x] 1476. With a rack's Auto Select on, you can't open another chain by hand: the list jumps back to the chain that last played (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. Auto Select follows a note as a chain takes it, not the last one all the time: the engine counts them (`Probe::chain_hits`)
- **To verify:** `app::view_tests::auto_select_leaves_a_chain_picked_by_hand` and `a_racks_notes_are_counted`

`src/rackview.rs:80`: The engine keeps `hit_chain` after the notes end, and this block selects it again on every frame, also after a click or Add Chain. Example: Turn Auto on, play a note that chain 1 takes, stop playing, then click chain 2. `nd.sel_chain` becomes 2, and on the next frame `ci (1) != d.sel_chain (2)` sets it back to 1. Chain 2's devices can't be edited until Auto is switched off.

**Fix:** Follow only when the probe's chain changes (remember the last one followed), or when a new note arrives.

### - [x] 1477. Just looking around in a drum kit or rack counts as an edit: it adds undo steps, clears Redo and marks the Set as changed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. what a device only shows is set in the Set and in the kept step alike (`App::show_in_device`): the pad, the pads in view, the kit's panels, the rack's chain and device, and a device folded
- **To verify:** `app::view_tests::looking_around_in_a_device_is_no_edit` (all seven)

`src/kitview.rs:210`: Clicking a pad or a chain (line 362) and scrolling the pads (lines 143 and 180) set `*changed`, and the selection and shown bank are part of the Set that `commit_now` compares. The rack does the same for chains and device tabs (rackview.rs 167 and 553). Example: Press Ctrl+Z twice, then click another pad to look at its settings. The click becomes a new undo step, so Redo is gone, and closing the Set asks to save changes although nothing you hear has changed.

**Fix:** Write these view-only fields to both the Set and the kept copy, as `show_playing_chain` does for Auto Select (#79).

### - [x] 1478. Long messages in the pop-up at the bottom right can't be read to the end: the text runs out of its box and off the window (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. the pop-up's text goes in lines, its box fits it, and a long message stays longer
- **To verify:** `app::view_tests::a_long_message_stays_in_the_window` (a wide and a narrow window)

`src/dialogs.rs:1268`: The box is at most 520 points wide, but the text is drawn on one line without wrapping or cutting. The width also counts bytes, so names with accents or non-Latin letters get a box that is too wide. Example: An error that names a long file path is shown with `notify`. The box starts about 536 points from the right edge, so everything past roughly 80 characters, often the reason itself, lies outside the window.

**Fix:** Lay the text out wrapped to the box's width and size the box from that layout.

### - [x] 1479. In the light themes, what a script prints is almost invisible in the Script window (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. printed lines have the text colour; errors, the assistant's line, the question before text is replaced, the code's words and the Console's warnings and errors are darkened until they read on a light ground
- **To verify:** `scripteditor::tests::the_script_window_reads_in_every_theme`

`src/scripteditor.rs:365`: Print lines have a fixed light grey (D8D8D8), and the colours for keywords, text, numbers and app calls (lines 96-100) are fixed colours chosen for a dark ground. Example: Choose PhotoCraft Pro (Light), whose panel is near white, and run the example that lists the tracks: the output is light grey on near white. Strings (8FC86A) and `app` (E8C44A) in the code are also hard to read.

**Fix:** Use `TEXT()` for printed lines and pass the word colours through `theme::ink` against the editor's ground.

### - [x] 1480. In the light themes, the warning that a rack's plug-in is missing can hardly be read (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. the missing plug-in's warning and its tab in a rack, and the placeholder's heading, use an amber that reads on their ground (`missing::missing_ink`)
- **To verify:** `app::view_tests::a_missing_plug_in_is_named_readably` (every theme)

`src/rackview.rs:586`: It is drawn in the fixed amber `MISSING_COL`, which has almost no contrast with a light ground. The device tab (line 548), the Script window's "Replace?" question (scripteditor.rs 268) and the Console's warnings (console.rs 273) use the same colour. Example: Choose PhotoCraft Pro (Light Gray): amber E8A838 on its grey panel B8B8B8 has a contrast of about 1.05 to 1. In the Script window the question whether to replace an unsaved script is practically invisible, with only the Replace and Cancel buttons showing.

**Fix:** Pass it through `theme::readable` against the ground it is drawn on.

### - [x] 1481. Moving through the browser list with the Up and Down keys loses the selected row: the list doesn't scroll along (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. the list scrolls to the row the Up and Down keys pick
- **To verify:** `app::view_tests::the_browser_scrolls_to_the_row_picked_by_key`

`src/browser.rs:2196`: The key handler only calls `select_browser_row`, and nothing in the file scrolls to a row. Example: Open Samples with more rows than fit, click the first one and hold Down. After the last visible row the selection goes on below the edge, so you hear or load items you can't see.

**Fix:** Remember that the selection moved by key and scroll that row into view when the list is drawn.

### - [x] 1482. Pressing the crossfader's handle moves it towards B at once (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. the handle is held where it was taken hold of; a press beside it brings its middle there
- **To verify:** `app::view_tests::the_crossfader_stays_under_the_pointer`

`src/controlbar.rs:1098`: The handle is drawn from its left edge, but the pointer's position is used as if it were that left edge, so its middle is 7 points off. Example: With the crossfader in the middle, click the centre of the handle without moving. The value becomes 0.5 + 7 / (slot width - 14), so the mix shifts towards B.

**Fix:** Subtract half the handle's width (7) from the pointer position, or keep the offset where it was grabbed.

### - [x] 1483. Humanize can silence notes at the edges of a clip (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:14 UTC. Humanize keeps each note in what the clip plays with the same helper. Reverse, beside it, turned a note ringing past the end round at where it stops, pushing the others past the clip's end: it turns at the end now
- **To verify:** `clippanel::edge_tests::humanize_and_reverse_keep_every_note_playing` (by the buttons)

`src/clippanel.rs:974`: It moves each start by a random amount and only stops it at 0, so a note can land past the clip's end, or before the loop start. Related to #1445 (Quantize) and #1454 (Groove), but in its own code. Example: A looping one-bar clip has a note just before beat 4, with a 1/4 grid and Humanize at 50 %. A push of up to half a beat puts it past `length`, where it never plays. With the loop starting at beat 2, a note on beat 2 pushed earlier is missed on every loop pass.

**Fix:** Keep a note that was inside the played part inside it (between loop start or 0 and the clip's end).

### - [x] 1484. With Loop off, a clip's Start can be put after its End, and it can't be put in the part past the loop length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 04:49 UTC. One `model::clip_start` beside `clip_end`, before it: used by the engine, the clip panel, the note editor, Consolidate, Convert, MIDI export, recording and the assistant's tools, which each worked it out from the loop's length. Start is limited by the End in both editors and in Set Start
- **To verify:** `clippanel::start_marker_tests::start_stays_before_the_end_and_can_pass_the_loop` (dragged, Set, and rendered)

`src/clippanel.rs:425`: Dragging Start and Set Start (line 406) limit it by `nc.length` only, not by the clip's own End marker, which may be earlier or later. Example: Loop off, length 16 beats, End at beat 4: drag Start to beat 8. `clip_end` then gives Start + 1/16 beat, so the launched clip stops almost at once. With End at beat 32, Set Start while the clip plays at beat 24 puts Start at 15.75 instead.

**Fix:** With Loop off, limit Start to just before `clip_end`, and let `clip_end` and the engine accept a Start past the loop length.

### - [x] 1485. Some Drum Bus controls can't be mapped to a MIDI controller or a key: Trim, Output and Dry/Wet, the Drive Type buttons and Comp (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:31 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:50 UTC. the Drum Bus's own controls can be mapped, and so can the granular instruments' Sample Start and End handles, Grain Studio's modulation amounts and the Drum Sampler's Length handle, found by the same test (`App::param_spot`)
- **To verify:** `app::view_tests::every_devices_controls_can_be_mapped` (every device, every control)

`src/drumbusview.rs:46`: They are drawn by `value_box` and `toggle_box`, which never call `map_spot` as `param_cell` does, although the Lessons say every knob can be mapped. Example: Put Drum Bus on a track and press Ctrl+M. Drive gets an orange map overlay, but Trim, Output and Dry/Wet get none, so clicking them can't start a mapping.

**Fix:** Call `map_spot` with `MapTarget::DeviceParam` for each of them.
