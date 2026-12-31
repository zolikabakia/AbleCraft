# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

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

### - [x] 1320. After a time signature change the control bar's song position and loop start fields count every bar as long as the first one, so they show and set other bars than the ruler (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:14 UTC, commit `fd7e4dc7` (Cycle 15 second validation and GitHub build 52865857142)
- **Fixed:** 2026-12-31 01:04 UTC. The position and loop start fields read, drag and take typed values in the ruler's bars (`Bars::Place` in controlbar.rs), through one pair of conversions on the Set: `Song::bar_of` (beat to bar) and `Song::bar_beat` (bar to beat), with `Song::bbs` for bar, beat and sixteenth. Looked through every `bar_len()` in src/: the time selection's and a comp's status lines, a locator's Edit title, where an imported MIDI file's clips end in the Arrangement, and how recorded clips grow use them now too; what is left are lengths, the grid's choices, session clips and Network Sync's quantum
- **To verify:** `bars_tests::the_control_bar_counts_the_rulers_bars` (both fields: shown, typed by part and whole, dragged), `bars_tests::bars_and_beats_turn_into_each_other`

`src/controlbar.rs:343`: Example: 4/4 changes to 3/4 at beat 4. The ruler's bar 3 begins at beat 7, but with the insert marker there the position reads 2. 4. 1, and typing 3 into it goes to beat 8, beside the bar line.

**Fix:** Show and read these two places through Song::bar_info (bar number, start and length), as the ruler does; only the loop's length may go on counting plain bars. Found by reading (lines 674 and 760 pass song.bar_len() to bbs_field), not tried.

### - [x] 1323. No test covers the rule that keeps bar lines and steps "no nearer than a sixteenth" in GridLines::apart (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:14 UTC, commit `fd7e4dc7` (Cycle 15 second validation and GitHub build 52865857142)
- **Fixed:** 2026-12-31 01:04 UTC. A test with a signature change that leaves a last step of an eighth of a sixteenth: the step, and the loop's end dragged against its start
- **To verify:** `bars_tests::a_last_short_step_is_passed_over` (fails with the rule taken out of `GridLines::apart`)

`src/arrange.rs:1`: The bar line tests of #1282 pass with that part taken out. Example: Someone simplifies the rule away; snapping then stops at two places a hair apart and no test tells.

**Fix:** Add a case with a signature change that leaves a last step shorter than a sixteenth, and see it fail without the rule.

### - [x] 1357. Showing a frozen track copies all its devices every frame (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:48 UTC. The view reads the frozen track's devices where they are
- **To verify:** `missing::portable_tests::a_frozen_tracks_view_copies_no_patch` (a 4 MB patch, the largest piece of memory a frame asks for)

`src/missing.rs:471`: `frozen_chain_view` clones the whole device list, with plug-in patches and zones, only to draw its rows. The project's review rules forbid big copies each frame. Example: Select a frozen track with a plug-in whose saved patch is several MB. Every repaint copies those megabytes, and the window stutters while the track is shown.

**Fix:** Collect the few fields the rows need from a borrow.

### - [x] 1370. MIDI notes played during the count-in are recorded into the song, although recording should only start at the marker (audio takes skip the count-in) (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. A key played in the count-in is counted from the count-in's end: let go before it, it isn't recorded; held into the song, it is recorded from there. For session clips and Record switched off with keys down too. A count-in that is stopped or jumped out of is over: it clicked on at the next Play from before its end
- **To verify:** `bars_tests::notes_in_the_count_in_are_not_recorded`

`src/app.rs:4485`: It happens whenever Count-In is on and keys are played before the count ends. Example: Count-In is 1 bar, a MIDI track is armed and Record is pressed at the song start. Two warm-up notes during the count have negative beats, so `record_into` makes a clip with a negative start, which the repair moves to 0 and the notes sound at the start of the song. At a later marker they land in the bar before it and alter what is there.

**Fix:** In `live_key` and `record_played`, skip notes that begin before `rt.count_in_end`, or clip them to it.

### - [x] 1371. Ctrl+X can silently delete notes that are not on screen instead of cutting the picked clip (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. Delete, Cut, Copy, Duplicate and the 0 key ask one question, `App::notes_in_hand`: notes are picked, the note editor is shown and has the keys. Paste of notes and the menus' ticks go by the same
- **To verify:** `picks_tests::cut_takes_notes_only_in_the_note_editor`

`src/app.rs:5596`: `copy` only checks that the detail mode is Clip, while Delete also checks that the panel is shown (`show_detail`) and has the focus (`pr_focus`). Example: Select notes in a clip, close the bottom panel, then press Ctrl+X to cut the selected clip. The clip stays, its selected notes disappear unseen, and Paste gives notes rather than the clip.

**Fix:** Use the same condition as `delete_selected`.

### - [x] 1372. "Duplicate" in a note's right-click menu duplicates the whole clip, not the picked notes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. With notes in hand Duplicate copies them right after themselves and picks the copies, from the menu, Ctrl+D and the command
- **To verify:** `picks_tests::duplicate_repeats_the_picked_notes`

`src/detail.rs:2447`: The menu item, and Ctrl+D while editing notes, call `duplicate_selected` (src/app.rs:3705), which never looks at the note selection. Example: Pick four notes in the piano roll, right-click and choose Duplicate. The notes stay as they were, and a copy of the entire clip appears in the next slot (possibly with a new scene) or later in the Arrangement.

**Fix:** When notes are being edited and picked, copy those notes directly after themselves.

### - [x] 1373. An Arrangement clip pasted into a Session slot loses its cut: it plays from the clip's beginning and at its full length (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. An Arrangement clip pasted into a slot plays the same piece: `ArrClip::into_session_clip` turns its cut into start and end markers (and keeps a looping clip's place in its loop). All three branches that put one in a slot use it
- **To verify:** `picks_tests::a_piece_pasted_into_a_slot_plays_that_piece` (audio and MIDI, looping or not, cut or not)

`src/app.rs:5822`: The Session branches of `paste` store only the inner clip and drop the Arrangement clip's `offset` and `len`. Example: Split an 8-bar audio clip at bar 5, copy the right half, switch to the Session View and paste it into a slot. The slot plays bars 1 to 8 rather than bars 5 to 8.

**Fix:** Turn the offset and length into the clip's start and end markers when pasting into a slot.

### - [x] 1374. After Bounce Track in Place on a MIDI track with take lanes, clicking a take lane can silence part of the track (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. Bounce Track in Place and Flatten let go of the take lanes (`Track::drop_takes`); a freeze keeps them, as Unfreeze brings the clips back
- **To verify:** `picks_tests::a_rendered_track_lets_go_of_its_takes`

`src/app.rs:6022`: The track becomes audio but its take lanes keep their MIDI clips, and `comp_take` puts one in place of the bounced audio; `flatten_track` (around line 6504) leaves them too. Example: Record two MIDI takes on a track, Bounce Track in Place, then click a clip in the still visible take lane. The bounced audio in that range is replaced by a MIDI clip on an audio track, which makes no sound.

**Fix:** Clear the take lanes, or refuse to comp them, once the bounce or flatten is permanent.

### - [x] 1375. A track the person named themselves can be renamed when something is dropped on it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. `model::is_default_name`: a number, then the kind. Both places use it, for clips and for devices
- **To verify:** `picks_tests::a_track_keeps_a_name_the_person_gave_it`

`src/app.rs:3078`: `name_track_after` treats any name ending in " Audio" or " MIDI" as a default name, and `place_device` (around line 3999) does the same with " MIDI". Example: A track is named "Room Audio". Dropping kick.wav on it renames the track to something like "3 kick"; dropping an instrument on "Drums MIDI" loses that name too.

**Fix:** Match the whole default name, a number followed by the kind.

### - [x] 1376. The count-in has the wrong length and accents when the marker is after a time signature change (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. The count-in starts whole bars of the song before the marker, each as long as it is there
- **To verify:** `bars_tests::a_count_in_counts_the_songs_bars` (Record pressed, the clicks and which are high)

`src/app.rs:2719`: `play_with_count_in` multiplies the number of bars by `bar_len()`, which is the bar of the Set's first signature. Example: The Set starts in 4/4 and changes to 3/4 at bar 5. Recording from bar 9 with a 1-bar count-in counts four beats, starting in the middle of a 3/4 bar, so the accented click is not on the beat before the entry.

**Fix:** Step back whole bars from the marker with `bar_info` or the bar lines, in the signature in force there.

### - [x] 1377. Capture MIDI can put a phrase off the downbeat in a Set with a time signature change (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. A phrase played along with the song begins on the bar line drawn there, its clip in bars of that length. What was kept for it is the place in the song; the engine's own clock was, which runs on when the playhead jumps
- **To verify:** `bars_tests::capture_begins_on_the_songs_bar` (keys played, also after a jump)

`src/app.rs:2591`: It finds the phrase's bar by dividing by the first signature's bar length. Example: The song goes from 4/4 to 3/4 at beat 4 and plays while a phrase is played starting exactly on the bar line at beat 7. Capture rounds down to beat 4, so the clip begins with three empty beats and its bars do not line up with the song's.

**Fix:** When the notes were played along with the song, take the bar start from `bar_info` at the first note's beat.

### - [x] 1378. The Arrangement's time ruler shows wrong minutes and seconds in a Set with tempo automation (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. The ruler's ticks go by the tempo lane, each counted on from the one before
- **To verify:** `bars_tests::the_time_ruler_follows_the_tempo_lane` (the labels' places, also scrolled)

`src/arrange.rs:1868`: `time_ruler` counts every beat at the Set's base tempo and ignores the tempo lane on Main. Example: The Set is at 120 BPM and its tempo lane drops to 60 from bar 9. The music at bar 17 is reached after 48 seconds, but the ruler shows 0:32 there.

**Fix:** Place and label the ticks with `model::secs_between` and `beat_after`, which follow the lane.

### - [x] 1379. An Arrangement clip whose loop or start marker is not at 0 is drawn with other notes or audio than it plays (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. A clip in the Arrangement or a take lane is drawn through `clip_pos` and `ClipPasses` (its passes, worked out the same way), its seams where a pass ends; a clip without Loop is drawn to its End. The clip editors keep drawing the clip's own timeline
- **To verify:** `bars_tests::an_arrangement_clip_is_drawn_as_it_plays` (loop start, start and end markers, offset, both kinds of lane, compared with `clip_pos`)

`src/arrange.rs:128`: `draw_clip_body_at` (also used for take lanes) repeats the picture from beat 0 every `length` beats, and the loop seam lines (line 684) do the same and ignore the clip's offset, while the engine plays through `clip_pos`. Example: An 8-beat clip has its loop start at beat 4 and lies 16 beats long in the Arrangement. It plays beats 0-8, then 4-8 and 4-8 again, but the lane shows 0-8 twice with one seam at beat 8. The notes under the playhead are not the ones heard, and cuts made by eye land in the wrong place.

**Fix:** Map beats with `clip_pos` in the picture and place the seams where the loop really wraps.

### - [x] 1380. A clip envelope on a device inside a rack cannot be shown, edited or cleared by itself (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. The Envelopes tab's chooser lists and finds devices at any depth, through `Device::each_named`, which the Arrangement's chooser uses too
- **To verify:** `picks_tests::an_envelope_on_a_device_in_a_rack_can_be_cleared`

`src/detail.rs:1182`: The Envelopes tab's Device chooser and its check at line 1149 look only at the track's own devices, while the engine plays envelopes in rack chains too and the Arrangement's chooser lists them (`device_auto_choices`). Example: Draw a filter cutoff envelope in a clip, then choose Group on that device. The envelope goes on moving the filter, but the Envelopes tab goes back to Clip Volume and no longer offers the device. The only way to stop the envelope is Clear All Envelopes, which takes the clip's others too.

**Fix:** List and look up devices at any depth, as the Arrangement does.

### - [x] 1381. The track status display shows a wrong pass count and pie for a looping clip whose loop or start marker is not at 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:04 UTC. The pass, the pie and the length come from the same passes; a one-shot counts down what plays of it
- **To verify:** `bars_tests::the_status_display_counts_the_loop`

`src/session.rs:395`: It divides the elapsed beats by the clip's whole length, although the loop repeats every `length - loop_start`; a one-shot's time left likewise ignores the Start and End markers. Example: An 8-beat clip loops from beat 4 to 8. It repeats every 4 beats, but the pie goes round once in 8 and the pass count drifts further behind with every pass.

**Fix:** Work it out from `clip_pos` and the loop span, and use `once_len` for one-shots.

### - [x] 1382. A mapped knob or fader that sends the value already set still makes an empty Undo step and clears Redo (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. At the root: a step is made only when the Set differs from the one before (`commit_now` compares them), so nothing that sets what is already set makes one, clears Redo or marks the Set as changed - whatever command it came from, scripts included
- **To verify:** `picks_tests::an_edit_that_changes_nothing_is_no_step` (a mapped fader, the Monitor button, a tuning, the time signature)

`src/app.rs:7718`: `set_mapping_value_on` always ends in `changed()`. The same mistake is in choosing what is already chosen: the Monitor button (src/arrange.rs:2788), the Track Tuning entries (src/session.rs around 1787 and 1796) and the time signature menu (src/arrange.rs around 1648). Example: Undo two edits, then a controller resends its current fader position, or the lit Monitor button is clicked. Nothing in the Set changes, but Redo is greyed out and the next Ctrl+Z appears to do nothing.

**Fix:** Call `changed()` only when the value differs.

### - [x] 1383. Some clip commands change an Arrangement clip that is not on screen while the Session View shows (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:40 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. `App::clip_out_of_sight` guards Split, Bounce to New Track, the 0 key, Create Fade, Quantize, Loop Selection, Rename and Snap to Scale; what the Clip View shows may still be edited. Every use of `selected_clip` in app.rs, actions.rs, editops.rs, convert.rs, command_run.rs and menus.rs was looked at
- **To verify:** `picks_tests::clip_commands_leave_a_clip_that_is_not_shown` (each command, with the clip shown and not)

`src/app.rs:5865`: Delete, Cut, Copy and Duplicate are guarded by `clip_is_elsewhere`, but `split_at_marker`, `bounce_to_new_track` and the 0 key (activate or deactivate) are not. Example: Select a clip in the Arrangement with the marker inside it, press Tab to go to the Session View, then press Ctrl+E or 0. The hidden Arrangement clip is split or deactivated with nothing visible changing.

**Fix:** Apply the same guard to these commands.

### - [x] 1393. Dragging a whole velocity zone against the left edge of the rack's zone editor makes it narrower on every frame until it collapses (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:50 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. The low end stops at 1, the lowest velocity saved, so the zone keeps its width
- **To verify:** `rackview::overflow_tests::a_velocity_zone_keeps_its_width_at_the_edge` (dragged frame by frame)

`src/rackview.rs:274`: The low end clamps to 0 but is saved as 1 while the high end stays at the width, so the next frame measures a zone one step smaller. Example: Zone 40-80 dragged left past the edge: frame 1 saves 1-40, frame 2 has w = 39 and saves 1-39, then 1-38, and so on. Within a second of holding, the chain answers almost no velocities. Just grabbing a full 1-127 zone and nudging it left also cuts its top.

**Fix:** For the velocity mode clamp the move to 1..=127, or keep the width measured at the grab.

### - [x] 1394. Settings > Audio > Turn audio off closes the engine directly, without finishing a running recording, stopping playback or releasing MIDI notes (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:50 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. The Settings button goes by the same switch as Options > Audio Engine On and turns it off through the same `audio_off`: the take ends in the Set, playback stops, hardware notes end. Found on the way: the audio came back by itself within three seconds of being turned off, as the screen's watch over a lost output opened it again; it leaves an output alone that was turned off
- **To verify:** `picks_tests::settings_turn_the_audio_off_as_the_menu_does`

`src/dialogs.rs:495`: The app's own `audio_on` flag also stays true, so the Options menu and the control bar still show the engine as on. Example: While recording, open Settings > Audio and click Turn audio off: the take is not put in the Set as #1261's fix does for the menu command, and external synth notes can hang. Options > Audio Engine On is still ticked, and choosing it turns the closed engine 'off' instead of on, so it takes a second click to get sound.

**Fix:** Call `toggle_audio_engine()` (or a shared on/off function) here, and set `audio_on` when the engine is turned on again.

### - [x] 1395. Stretch x2 or /2 on selected notes moves them to another place in the clip instead of stretching them where they are (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:50 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 01:25 UTC. The picked notes are scaled around the first of them
- **To verify:** `stretching_picked_notes_leaves_them_in_place` in app.rs (x2 and /2, picked and not)

`src/clippanel.rs:933`: Each note's start is multiplied from the clip's beat 0, not from the first selected note. Example: In a 4-bar clip select the notes of bar 3 (beats 8-12) and click x2: they land on beats 16-24, past the clip's end, and are not heard. With /2 they land on beats 4-6, on top of bar 2's notes.

**Fix:** When notes are selected, scale each start around the earliest selected start.
