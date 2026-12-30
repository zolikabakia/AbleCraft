# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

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

### - [x] 1206. The note editor's insert mark stays when another clip is shown, so pasted notes can land past a shorter clip's end (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)
- **Fixed:** 2026-12-30 21:24 UTC. The insert mark is kept with the clip it was set in (by the clip's id), and is there only in that clip: a paste elsewhere goes to the clip's start.
- **To verify:** `detail::editor_use_tests::the_insert_mark_stays_with_its_clip` (set by a click in a long clip, notes pasted into a short one, and back).

`src/app.rs:5488`: By reading only: `pr_insert` is not cleared when another clip is shown, and since #1152 a paste of notes uses it. Example: Click at beat 32 in a long clip, open a 4-beat clip and paste notes: they land at beat 32, past the end of the clip, and are not heard.

**Fix:** Clear it when the shown clip changes, or hold it within the clip.

### - [x] 1207. An assistant's edit lets go of the locator the person picked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)
- **Fixed:** 2026-12-30 21:24 UTC. Putting the selection back after an assistant's edit is not counted as a pick (`Selection::put_back`).
- **To verify:** `app::app_tests::an_assistants_edit_keeps_the_picked_locator` (a set_mix call, then Delete).

`src/mcp_live.rs:1491`: By reading only: putting the selection back after an assistant's edit calls `set_track`, which counts as a new pick, so since #1148 the person's picked locator is let go. Example: Pick a locator, let an assistant change a volume, then press Delete: the locator is no longer picked, so Delete goes to the selected track instead.

**Fix:** Do not count a pick when the selection is only put back.

### - [x] 1233. A long arrangement clip whose sample is missing can freeze the window (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:58 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:20 UTC. The hatching over a missing sample is drawn only where it is on screen, its lines counted by an integer, so neither a long clip nor a far scroll adds any.
- **To verify:** `arrange::menu_delete_tests::a_long_missing_clip_draws_only_what_is_on_screen`

`src/missing.rs:102`: `draw_missing_audio` steps its hatching across the whole clip body in 10 px steps, and `arrange.rs:661` passes a body that isn't cut to the screen; only the painter is clipped. Example: A Set holds an audio clip 1,000,000 beats long (the allowed maximum) whose file is missing. At the largest zoom (400 px a beat) it is up to 4e8 px wide, which is tens of millions of line segments every frame. Scrolled far to the right, `x` is near -4e8, where an f32 step is 32, so `x += 10.0` no longer changes `x` and the loop never ends. An ordinary 600-beat clip with a missing sample already draws about 24,000 segments a frame at that zoom.

**Fix:** Start and stop `x` at `p.clip_rect()`, as the waveform branch in `draw_clip_body_at` does, and count the steps with an integer.

### - [x] 1262. Recording into a playing Session clip with Overdub off (the default) keeps only the last-released note of a chord or overlapping legato phrase. record_note erases every clip note that overlaps the finished note, including notes recorded a moment earlier in the same pass (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Without Overdub, a recorded note clears what was in the clip under it, but never the notes of its own pass that sounded together with it (`rec_pass` remembers them).
- **To verify:** `recording_tests::a_chord_recorded_over_a_clip_is_kept_whole`

`src/app.rs:4441`: Example: Overdub off, armed MIDI track, Session Record into a slot, play C-E-G together and let go: each release removes the notes already written over the same beats, and one note of the chord is left.

**Fix:** Erase only notes that were in the clip before this recording pass (remember what the pass has added and leave it out of the retain).

### - [x] 1263. Pressing Stop while recording throws away MIDI notes still held down, so a held final chord is never recorded. stop() and stop_pressed() (2290) clear rec_notes without writing them (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Stop, Pause and switching Record off write the notes still held, up to that beat and within the punch points (`record_held_notes`, `end_playing`).
- **To verify:** `recording_tests::stopping_records_the_keys_still_down`, `recording_tests::stopping_keeps_to_the_punch_points`

`src/app.rs:2276`: Example: Record on an armed track, hold the last chord and press Stop or Space while holding it: the clip ends without that chord.

**Fix:** Before clearing, write each held note up to the stop position through the same path as a note-off.

### - [x] 1264. Opening another Set or making a new one while audio is being recorded loses the take, or puts it in the wrong Set. fresh_set_view only stops the engine (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Every way to another Set (menu, scripts and MCP) first ends the recording and puts its take in the Set it was played for (`finish_recording`); a Set that was still loading doesn't replace one being recorded into, and a new Set forgets everything of the old recording (`forget_recording`).
- **To verify:** `recording_tests::another_set_or_closing_asks_about_the_recording`, `recording_tests::a_new_set_starts_with_no_recording`, `recording_tests::a_set_still_loading_does_not_end_a_recording`

`src/app.rs:4605`: The takes stay in it, and the next audio_input_tick places them by track uid, which the new Set reuses. Example: Record audio on the first audio track of a saved Set, then File > New: the recorded audio appears as a clip on the new Set's track with the same uid, or vanishes if there is none.

**Fix:** Finish and place running takes (arrangement and slot) before the Set is replaced, or discard them with a notice.

### - [x] 1265. Quitting or opening another Set during an audio recording can lose the take without a question (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Closing the window or opening another Set places the running take and marks the Set unsaved before it is checked for changes, so the question comes up (`window_closing`, `request`).
- **To verify:** `recording_tests::another_set_or_closing_asks_about_the_recording`

`src/app.rs:4487`: The take is not in the Set and does not set `modified` until recording stops, so request() and the close check (8497) see nothing unsaved. If the question does come, Save (save_to, 4910) writes the Set without the take. Example: Save the Set, record ten minutes of audio, then close the window while still recording: AbleCraft quits without asking and the take is gone.

**Fix:** Stop and place running takes before request(), the close check and saving, or treat a running audio take as unsaved.

### - [x] 1266. A hosted plug-in's sound can be lost or reset when its track or device is deleted and brought back with Undo, or when it is duplicated or copied (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:47 UTC. Before a Set without a running plug-in goes to the engine, its patch goes into every step of the history that has it (`keep_leaving_patches`: every delete, Undo and Redo); Duplicate, the clipboard, Save as Default Track and Save as Default Preset take the patch as it is now (`take_patches`). #1046 and #1090 added the patch to single commands and missed the others; the first part now sits where every edit reaches the engine.
- **To verify:** `patch_tests::undo_brings_a_plug_in_back_with_its_patch`, `patch_tests::copies_of_a_plug_in_have_its_patch`

`src/app.rs:2797`: The Set in memory holds only an old copy of the plug-in's own patch, or none, because only saving a file (in a throwaway copy), Freeze, renders and Save Preset fetch the current one. #1046 and #1090 fixed those cases, but not delete_track, delete_picked_device (3471), duplicate_track (2836), set_clipboard's callers, or Cut and Copy in the device menu (src/detail.rs:641). Example: Load a VST3 synth, choose a patch in its own window that its parameters do not fully describe, then delete the track and press Undo: the new plug-in instance starts from the old or missing state, and the patch is gone. Duplicate Track gives a copy with the wrong sound in the same way.

**Fix:** Call keep_hosted_states() before a hosted plug-in is removed, duplicated or copied.

### - [x] 1267. Following an external MIDI clock can change the tempo on screen while playback keeps the old one. follow_clock calls tempo_outside_history, which changes the Set but does not hand it to the engine (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. `follow_clock` hands the engine the Set when the tempo changed, as Network Sync does.
- **To verify:** `app_tests::a_followed_clocks_tempo_is_what_plays` sends clock ticks and reads the engine's tempo.

`src/app.rs:6651`: Network Sync (8013) and the Tempo Follower (7878) call sync_engine_now after it. Example: An input set to Sync sends clock at 100 BPM to a 120 BPM Set with nothing being edited: the control bar shows 100, but the engine plays its last handed-over Set at 120 until some edit syncs it.

**Fix:** Call sync_engine_now() when tempo_outside_history returns true, and test the engine's tempo as well as song.tempo.

### - [x] 1268. Dropping several audio files from the desktop on an Arrangement track keeps only the last one (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:24 UTC. Files dropped from the desktop go through the same placing as Import Audio (`add_audio_files`): one after another on a lane, in the following empty slots in the Session. #164 had changed the menu command only.
- **To verify:** `app::app_tests::dropping_several_files_keeps_them_all` (three files dropped on a lane and on a slot), and `importing_several_files_keeps_them_all`.

`src/app.rs:8159`: Every file gets the same drop target and beat, and each new clip replaces what lies there. #164 fixed this for Import Audio only. Example: Select three WAV files in Explorer and drop them at bar 5 of an audio track: only the third remains where all three landed.

**Fix:** Place the dropped files one after another, as import_audio_files does, for Arrangement lanes and also for Session slots.

### - [x] 1269. Delete can remove the clips in an old time selection instead of what was picked last (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:24 UTC. The time selection is let go wherever something else is picked: a clip dragged by its title, its edge or its fade, a locator (also by a right-click), and - the same mistake - a track's title and a device.
- **To verify:** `arrange::menu_delete_tests::delete_takes_what_was_picked_after_the_time_selection` (each of them, then Delete).

`src/arrange.rs:741`: Only a plain click on a clip clears arr_sel. Dragging a clip by its title (760), resizing it (796), dragging its fade (843), or clicking a locator's triangle (1553) picks that thing but keeps the time selection, which delete_selection tries first. Example: Select bars 1-4 over some clips, then click a locator at bar 20 (or drag a clip at bar 20 by its title) and press Delete: the clips in bars 1-4 are deleted and the locator or clip stays.

**Fix:** Clear arr_sel wherever one of these picks something outside the time selection.

### - [x] 1270. Commands act on a clip that is not on screen after switching between Session and Arrangement, because the picked clip survives the switch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:24 UTC. Delete, Cut, Copy, Duplicate and Import Audio use the picked clip only while the view that shows it is up (`shown_clip`), and say where it is otherwise; the pick itself stays, so it is there after switching back. #816 had looked at a Session clip under Delete and Cut only.
- **To verify:** `app::app_tests::a_clip_picked_in_the_other_view_is_left_alone` (four commands both ways round, and Import Audio).

`src/app.rs:3573`: Duplicate, Copy (5298) and Import Audio (5195) use a leftover Session slot in the Arrangement. In the Session View, Delete (3397) and Cut (5333) remove a leftover Arrangement clip. #816 guarded only the Session half of Delete and Cut. Example: Pick a clip in the Arrangement, press Tab to the Session View and press Delete: the unseen Arrangement clip is deleted. The other way round, Ctrl+D copies an unseen Session clip and may insert a scene.

**Fix:** Ignore a picked clip that belongs to the other view in all of these, or clear it on a view switch.

### - [x] 1271. A note played on the computer keyboard can sound on after its key is let go. handle_keys skips key releases while a text field or Rename is active, while Ctrl or Alt is held (7613), and after the computer keyboard is switched off (7753). release_stuck_notes only covers loss of window focus (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:04 UTC. A note key's release ends its note before anything else is asked: typing, Ctrl or Alt held, the computer keyboard switched off.
- **To verify:** `app::picked_things_tests::a_note_keys_release_always_ends_its_note`

`src/app.rs:7545`: Example: Hold A to play a note, press Ctrl, let go of A, then let go of Ctrl: the note-off is never sent and the note keeps sounding.

**Fix:** Handle releases of keys in held_keys before these early `continue`s.

### - [x] 1272. Capture MIDI gets wrong note times when the tempo changes while the transport is stopped. idle_clock multiplies all the time since AbleCraft started by the current tempo, so a small tempo change shifts every later stamp by many beats (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Capture MIDI remembers keys in seconds and turns them into beats once, at the tempo of the moment of capture; keys played while the Set runs keep their beat.
- **To verify:** `recording_tests::capture_midi_survives_a_tempo_change`

`src/app.rs:2475`: Example: After an hour open, play a phrase and change the tempo from 120 to 119 in the middle: later stamps jump back 60 beats, so Capture gets notes with negative or huge lengths in the wrong order.

**Fix:** Stamp in seconds and convert to beats once, when capturing.

### - [x] 1273. Launching a scene that has a tempo or time signature adds an undo step and clears Redo even when the Set already has those values (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. Each of them is an edit only when the value differs: a scene's tempo and signature, Tap Tempo, a control surface's faders, Pan and Pan Centre, the mixer's Pan Centre, Clear Envelope and Clear All Envelopes. #978 and #1166 had looked at drags and commands, not at these buttons.
- **To verify:** `app::picked_things_tests::setting_what_is_set_already_keeps_redo` (every one of them, first as a real change, then again with a step to redo).

`src/app.rs:2690`: The same unconditional changed() is in tap_tempo (2712), Pan Centre (6752), the Pan Centre triangle in the mixer (src/session.rs:1669), and Clear Envelope / Clear All Envelopes on a lane with none (src/arrange.rs:2464). Example: Undo an edit, then launch a scene whose stored tempo equals the Set's: Redo is gone, the Set is marked modified and an empty step sits in the history.

**Fix:** Call changed() only when a value differs, with crate::model::moved as #1166 did.

### - [x] 1274. Playing notes in record mode makes empty undo steps when no track actually records them. record_note calls changed() at its end even when its list of recording tracks is empty (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. `record_note` marks the Set changed only when a track took the note.
- **To verify:** `recording_tests::notes_no_track_records_are_no_edit`

`src/app.rs:4473`: Example: Record is on and the notes go to a track that only monitors, or whose clips are locked: every key played adds an empty undo step, clears Redo and marks the Set modified.

**Fix:** Call changed() only if a note was written.

### - [x] 1275. Recording in a newly opened Set can add notes to one of its existing takes instead of starting a new one. replace_song clears neither take_pass nor rec_notes, which stop() does clear, and track uids are reused between Sets (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. A new Set forgets the pass, the held keys and the takes of the Set before it (`forget_recording` in `fresh_set_view`).
- **To verify:** `recording_tests::a_new_set_starts_with_no_recording`

`src/app.rs:4526`: Example: With take lanes showing, record into take 1 and open another Set while playing: recording on its track with the same uid writes into that track's saved take 1.

**Fix:** Clear take_pass and rec_notes in replace_song.

### - [x] 1276. Paste Bounced Audio can render a clip through an unrelated track after another Set is opened. clip_src keeps the old Set's track uid, and the new Set can have a different track with that uid (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:24 UTC. The track a copied clip came from is forgotten when another Set comes in, whoever brings it.
- **To verify:** `app::app_tests::paste_bounced_never_uses_another_sets_track`.

`src/app.rs:5921`: Example: Copy a clip from a synth track, open another Set whose track with the same uid is a drum kit, then choose Paste Bounced Audio: the clip is rendered through the drum kit.

**Fix:** Clear clip_src in replace_song, so the existing message that the track is gone appears.

### - [x] 1277. Opening a Set can be refused with "the Set on screen changed while it loaded" although nobody edited anything (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. `App::own_edits` leaves out the tempos that came from outside; `poll_opening` compares it. So do the Rename dialog, which closed for the same reason, and a running script, whose changes were thrown away (the followed tempo stays when they are applied).
- **To verify:** `app_tests::a_followed_tempo_lets_a_set_open` (with the Rename dialog, and an edit that still wins), `scriptview::tests::a_followed_tempo_doesnt_stop_a_scripts_changes`.

`src/app.rs:4702`: A tempo followed from MIDI clock, the Tempo Follower or Network Sync bumps edit_gen through tempo_outside_history, and poll_opening treats that as an edit. Example: With a drifting MIDI clock being followed, open a large Set that takes a few seconds to load: the tempo moves by 0.1 BPM meanwhile and the Set is not opened.

**Fix:** Do not count outside tempo changes in this check, for example with a separate counter for them.

### - [x] 1278. Closing AbleCraft after changing a sound only in a plug-in's own window can lose that sound without asking. read_engine writes the window's parameter edits straight into the Set but never marks it modified (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:47 UTC. A control moved in a plug-in's own window, or the plug-in saying its sound changed, marks the Set unsaved (without an undo step). Also: a plug-in in a rack was looked for only among the track's own devices here, so its window closed at once and its changes were lost.
- **To verify:** `patch_tests::a_change_in_a_plug_ins_window_is_asked_about`

`src/app.rs:7918`: Example: Open a saved Set, spend time on a patch in the plug-in's window and close AbleCraft: no "Save changes?" question appears and the patch is lost.

**Fix:** Set `modified` when an edit from a plug-in window arrives, without an undo step per edit if that is unwanted. Check whether leaving it out was deliberate.

### - [x] 1279. Dragging several selected notes to the edge of the editor flattens the chord or phrase (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. The whole selection moves by one amount, as far as its first, highest or lowest note can go. #1147 did this for the arrow keys and did not look at the drag.
- **To verify:** `detail::editor_use_tests::dragged_notes_keep_their_distances_at_the_edges` (the start, the top and the bottom, and back again).

`src/detail.rs:2566`: Each note is limited to beat 0 and to pitches 0-127 on its own, so the spacing is lost once the mouse is released there. #1147 fixed this for the arrow keys only. Example: Select notes at beats 0, 1 and 2, drag them two beats left and let go: all three start at beat 0, and dragging back does not restore them.

**Fix:** Limit the shared beat and pitch step by the earliest, lowest and highest selected note before applying it.

### - [x] 1280. The mixer under the Arrangement and in the Second Window cannot be scrolled sideways, so tracks past its right edge cannot be reached there. mixer_row places its strips by session_scroll_x, but only the Session View's own drawing changes or limits that value (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:20 UTC. The mixer row has a sideways scroll of its own (wheel sideways, Shift+wheel, middle-button drag, the same helper the Session View uses), held to its own content, under the Arrangement and in the Second Window.
- **To verify:** `arrange::menu_delete_tests::the_mixer_row_scrolls_to_the_last_track`

`src/session.rs:646`: Example: In a Set with 30 tracks, show the mixer in the Arrangement and scroll sideways over it: nothing moves, and the later tracks' faders can only be reached by scrolling in the Session View first.

**Fix:** Handle sideways wheel, Shift+wheel and middle-drag scrolling in mixer_row too, limited to its own content width.

### - [x] 1281. The crossfader A and B buttons do nothing on a MIDI track without an instrument, yet each click adds an empty undo step. mixer_strip's branch for such tracks copies back only mute, solo and arm, while strip_buttons still draws the A/B buttons and changes nt.xfade (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. The strip of a track with no instrument keeps what its A and B buttons set.
- **To verify:** `session::menu_delete_tests::a_silent_tracks_crossfade_buttons_work`.

`src/session.rs:1553`: Example: Turn on View > Mixer Controls > Crossfader and click A on an empty MIDI track: the button stays unlit, Redo is cleared and the Set is marked modified.

**Fix:** Copy nt.xfade back in that branch too, or do not draw the buttons there.

### - [x] 1282. After a time signature change, clips, selections and the loop can snap to places beside the drawn bar lines. snap rounds to multiples of the grid counted from beat 0, while the bar lines (501-512) restart at each signature change (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:09 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:20 UTC. What is snapped in the Arrangement (clips, selections, markers, loop, automation points, the insert marker by the arrow keys) lands on the grid lines as they are drawn: they start again at every bar line, and a grid of bars follows each signature's bars (`Song::grid_lines`).
- **To verify:** `arrange::menu_delete_tests::snapping_follows_the_bar_lines`

`src/arrange.rs:409`: Example: A 4/4 Set changes to 3/4 after one bar, with a 1-bar grid: bar lines are drawn at 4, 7 and 10, but a dragged clip snaps to 4, 8 and 12.

**Fix:** Snap relative to the start of the bar that holds the beat, using song.bar_info, and use the same function in auto_lane_ui (2272).

### - [x] 1283. Opening a Multi Sampler zone whose sample file is missing wipes the zone's End and then its Start, without anyone touching them (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. Start and End, and every other field of a zone, are drawn as they are: a value outside a control's range (or a part of a sample that isn't found) is shown and kept until it is changed by hand; with the sample missing Start and End can't be dragged.
- **To verify:** `zoneview::shown_zone_tests::showing_a_zone_changes_nothing`

`src/zoneview.rs:194`: With no audio data `dur` is 0, so the End field's range collapses to 0. egui's DragValue clamps the existing value on draw and reports it as changed (End here, Start at line 187; Vel at 154 and Beats at 211 also clamp on draw). Example: Open a Set with a missing sample in a zone set to 0.5-1.2 s and show the zone view. End becomes 0 (whole sample) on the first frame and Start becomes 0 on the next, as an unasked edit and undo step. After the sample is relinked, the zone plays the whole file.

**Fix:** Show Start and End disabled while the sample has no data, and use `clamp_existing_to_range(false)`.

### - [x] 1284. Choosing Don't Save and then cancelling the Open file picker leaves the changed Set marked as saved (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 19:35 UTC. Don't Save no longer clears the unsaved mark; only the Set that takes this one's place does.
- **To verify:** `recording_tests::dont_save_then_no_file_keeps_the_changes_marked`

`src/dialogs.rs:227`: `save_prompt` clears `modified` before `do_action`, which for Open only shows a picker. Example: Edit a Set, choose File > Open, click Don't Save, then cancel the picker. The title loses its *, and quitting now closes without a question, so the edits are lost.

**Fix:** Clear `modified` only once the Set is really replaced or the app closes, or put it back when the picker is cancelled or the file won't open.

### - [x] 1285. Use It on an assistant's proposal replaces the person's unsaved script with no question (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:52 UTC. Use It asks first when the script in the editor is saved nowhere (the window's own question, "Replace it with the assistant's version?"); Cancel keeps both, and Dismiss takes the question away with the version
- **To verify:** `use_it_asks_before_it_replaces_unsaved_work` (scripteditor.rs: the drawn window's buttons)

`src/scripteditor.rs:439`: `script_act` calls `use_proposal()` straight away, while examples, saved scripts and save-over all go through `Ask`. Example: Write a script without saving it, let an assistant propose another one beside it, and click Use It. The unsaved script is replaced without the warning that every other replacing action gives.

**Fix:** Ask in the same way when the script has unsaved changes.

### - [x] 1286. The Automation Arm button does nothing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:52 UTC. New `src/ride.rs`: with Automation Arm on and the timeline playing, a volume or pan moved in the mixer, in a track header, on Main, by a mapped control or a control surface is written into its lane from where the move starts, held still where the hand is still and round the loop; once let go the lane goes on as it was. A move and its points are one undo step. Nothing is written on a track a session clip took over. The button is off when AbleCraft starts now: lit, every level set while listening would be written into the song. The manual says all this (The Window, Arrangement View, Recording)
- **To verify:** `a_fader_moved_while_playing_is_written_into_its_lane`, `a_move_goes_over_a_lane_and_the_lane_goes_on`, `a_mapped_knob_writes_its_moves`, `a_held_fader_is_heard_and_goes_round_the_loop`, `nothing_is_written_when_the_timeline_isnt_what_plays` (ride.rs: the drawn button, faders and knobs)

`src/controlbar.rs:718`: Its hint says that with it on, moving a track's volume or pan during playback writes automation points, but clicking only flips `auto_arm`, which no other code reads, and no code records fader moves into a lane. Example: Leave Automation Arm lit (it is on by default), play the arrangement and ride a track's fader. No point is written to its lane, and the moves are not in the song on the next playback.

**Fix:** Write points from the mixer's volume and pan changes while playing with it on, or remove the button and its line in `docs/02-interface.md`.

### - [x] 1287. After a script prints as many lines as the output list keeps, everything that follows is dropped, including the error line and the list of changes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:52 UTC. In a full output list what the script did, how it ended and why it failed take the place of the oldest printed lines (then of changes); every line left out is still counted
- **To verify:** `a_full_output_still_says_what_happened` (scriptview.rs: a trial, a run and a failing run after 3,000 printed lines)

`src/scriptview.rs:237`: `script_out` applies `MAX_OUTPUT` to every kind of line. Example: A trial run prints a few thousand lines in a loop and then makes changes. The result line gives a number of changes listed, but the output shows none of them; a script that fails after such a loop shows no error line in the output.

**Fix:** Drop the oldest Print lines to make room for Error, Change and Info lines, or reserve room for them.

### - [x] 1288. Only the first few stored macro variations of a rack can be reached (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. The variations are a row that scrolls with arrows at its end: one helper, `widgets::list_row`, made of the device tabs' own code (#790 gave it only to the tabs), now draws the tabs, the variations and the drum kit's chips
- **To verify:** `every_stored_variation_can_be_reached` (rackview.rs: the last of twelve scrolled to and clicked, then the first)

`src/rackview.rs:403`: The row stops drawing at the first button past the edge (`break`), with no scrolling or menu, so later variations can't be recalled, overwritten or deleted. Example: Store six macro variations in a rack. The last ones never appear, although they are saved in the Set.

**Fix:** Scroll the row with `list_first` and `list_arrow`, or put the variations in a menu.

### - [x] 1289. A device inside a rack chain shows only the controls that fit; the rest can't be seen, edited or mapped to a macro there (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. The control grid scrolls by the wheel and by two arrows at its end, a page at a time; each device keeps its place
- **To verify:** `every_control_of_a_chains_device_can_be_reached` (rackview.rs: every control of a Grain Studio in a chain, the last one turned)

`src/rackview.rs:643`: The control grid stops at the right edge (`break`) and has no paging or scrolling. Example: Put a device with many controls, such as Grain Studio, in a rack chain and pick it. The controls past the last column that fits are missing, with nothing to show that there are more.

**Fix:** Page or scroll the grid.

### - [x] 1290. Effects on a drum pad past the first few can't be reached (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. Both rows of effect chips scroll (`App::fx_chips`, on `widgets::list_row`), the effect being edited is kept in view, and + stays clear of them
- **To verify:** `every_effect_on_a_pad_or_a_return_can_be_reached` (kitview.rs)

`src/kitview.rs:564`: The Pad Panel's row of effect chips stops at the first one that doesn't fit (`break`), and the kit's return chains do the same at line 441. Example: Add five effects to one pad and close their windows. The last ones have no chip, so they still sound but can't be edited, switched off or removed.

**Fix:** Scroll the row, or list the effects that don't fit in a menu with edit, on/off and remove.

### - [x] 1291. The high edge of a narrow key, velocity or chain-select zone can't be dragged (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. The edge nearer to where the button went down is taken; a zone too narrow to tell its edges apart opens the way it is dragged. The cause went deeper than the write-up says: what was grabbed was kept as an f64 and read back as an f32, so it was never found and every drag moved the whole zone
- **To verify:** `a_narrow_zones_edges_can_both_be_dragged` (rackview.rs: narrow, at 0, and a wide zone's edges and middle)

`src/rackview.rs:251`: The grab tests the low edge first within 5 points, so a zone only a few points wide always grabs its low edge, which can't pass the high one. Example: Set a chain's zone to a single key, then try to drag it wider to the right. Nothing moves; a zone at 0-0 can't be dragged at all.

**Fix:** Take the nearer edge, and for a tiny zone choose the edge by the drag's direction.

### - [x] 1292. Extract Chain turns a silenced chain back on (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:38 UTC. Extract Chain gives the track the chain's On and Solo; a track has no zones, so the notice names the key, velocity or chain zone it plays without. The manual says what Extract Chain does.
- **To verify:** `rackview::extract_state_tests::an_extracted_chain_stays_off_or_soloed` through the chain's menu.

`src/rackview.rs:759`: `extract_chain` copies the chain's devices, name, volume and pan, but not its mute or solo, and it drops the key, velocity and select zones without saying so. Example: Switch a rack chain off, then choose Extract Chain. The new track sounds at once. A chain limited to the low keys now answers to the whole keyboard.

**Fix:** Carry mute and solo over to the new track, and keep the zones or name them in the notice.

### - [x] 1293. Dragging the Pitch box in the clip panel flattens a chord at the end of the note range (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. The Pitch box moves the picked notes together, as far as the highest or lowest can go; at the end it is no edit.
- **To verify:** `clippanel::arp_tests::the_pitch_box_keeps_a_chord_at_the_ends_of_the_range` (dragged both ways).

`src/clippanel.rs:861`: Each note is clamped to 0-127 on its own, so the top notes stop while the others keep moving. Example: Select a chord with notes at 120, 124 and 127 and drag the Pitch box up by 7. All three end on 127, and dragging back down moves them as one pitch, so the chord is lost.

**Fix:** Limit the step so that the highest and lowest picked notes stay in range, and move all notes by the same amount.

### - [x] 1294. The crossfader's position is not part of the Set (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:30 UTC. The position is `Song::xfader` (older Sets: the middle; held to 0..1): saved with the Set, an undo step, and replaced with the Set. `App::xfader` is gone.
- **To verify:** `app_tests::the_crossfader_belongs_to_the_set` clicks the fader in the control bar, undoes, saves, starts a new Set and opens the saved one.

`src/controlbar.rs:1056`: It lives only in `App::xfader`, while each track's A or B side is saved, and `replace_song` doesn't reset it. Example: Move the crossfader fully to A, then open another Set that has tracks on B. Those tracks are silent, and with the crossfader hidden nothing shows why. A Set saved with the fader at one side also sounds different after a restart.

**Fix:** Keep the position in the Song, or at least put it back to the middle when another Set opens.

### - [x] 1295. Ctrl + wheel zoom in the sample view runs away from the pointer instead of zooming around it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. What is under the pointer stays under it as the view zooms
- **To verify:** `ctrl_and_the_wheel_zoom_around_the_pointer` (grainview.rs: at three places, six steps each)

`src/grainview.rs:267`: It sets the middle of the view to the point under the pointer, so that point jumps to the centre and the next wheel step picks a different one. Example: Rest the pointer near the right end of the waveform and turn the wheel with Ctrl held. Each event moves the view further right, so the spot aimed at slides away to the left.

**Fix:** Keep the point in place with `mid_f = at + (0.5 - pointer_fraction) / zoom`.

### - [x] 1296. Tags a person adds to a sample disappear or land on other files when samples share a name (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:13 UTC. The person's tags are kept by what the item is (as favorites are), not by its name; tags kept by name before are read as they were and carried over to every row that showed them. #625 and #686 kept the name and only added its other spelling.
- **To verify:** `browser::tag_and_key_tests::a_tag_stays_with_its_file`

`src/browser.rs:1142`: `user_tags` is keyed by the name shown, which becomes `folder/name` in All once two samples have the same name. Example: Tag Kick.wav in All, then add a second folder that also holds a Kick.wav. In All the first now shows as 808/Kick.wav and its tag is gone, while in Samples both files show the tag.

**Fix:** Key the tags by `fav_key` or the path, and carry the old entries over.

### - [x] 1297. Turning the wheel over a menu or floating window also scrolls the panel beneath it, and in a drum kit it changes the Set (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. `list_first`, the pad grid and the clip panel take the wheel only where nothing lies on top. The same mistake in the Session's scenes and columns (`sideways`, the mixer's too), the timeline and the note editor is fixed with it (the note editor's has no test of its own)
- **To verify:** `the_wheel_over_a_window_leaves_the_panel_beneath` (widgets.rs: pads, chains, clip panel, scenes, tracks, timeline, each with and without a window on top)

`src/widgets.rs:216`: `list_first` tests only whether the pointer is inside the rectangle, not whether something lies on top; the same is done in `src/kitview.rs:142` (pad grid, which edits `pad_view`) and `src/clippanel.rs:317`. Example: Open a tool window over the drum kit's pads and scroll inside it. The pad grid behind it moves to other pads, and the Set is marked changed.

**Fix:** Use `ui.rect_contains_pointer(...)`, as the kit's chain list does.

### - [x] 1298. Edit > Delete is greyed out for a picked device on Main or a return track, although the Delete key removes it and Cut and Copy are enabled (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:24 UTC. Edit > Delete can be chosen while a device is picked.
- **To verify:** `app::app_tests::the_edit_menus_delete_takes_a_picked_device_anywhere` (on a return and on Main, through the menu).

`src/menus.rs:420`: The entry's condition checks only clips, tracks and a time selection. Example: Click a device on a return track and open the Edit menu. Cut and Copy work, but Delete can't be chosen.

**Fix:** Add `self.sel.device().is_some()` to it.

### - [x] 1299. Add Interval can freeze the window on a clip with very many notes (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 21:19 UTC. Add Interval looks each copy up once instead of comparing every pair, stops at the note limit the other tools keep to, and says so.
- **To verify:** `clippanel::arp_tests::add_interval_on_a_big_clip_is_quick_and_bounded` (60,000 notes, the button), and `add_interval_makes_no_doubled_notes`.

`src/clippanel.rs:1446`: `add_interval` compares every new note with every note in the clip, and it ignores the note limit the other tools keep to. Example: Select all notes of a 100,000-note clip and click Add Interval. That is billions of comparisons on the interface thread, so the window stops answering.

**Fix:** Look notes up in a set of (pitch, rounded start), as Arpeggiate does with its map, and stop at `MAX_GEN_NOTES`.

### - [x] 1300. The clip panel shows Global for a clip whose own launch quantization is 4 Bars, 8 Bars or a triplet (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. The list is the control bar's own (`LAUNCH_QUANTS`) with Global first; another value is shown in beats. The control bar's own field used to say 1 Bar for such a value and does the same now
- **To verify:** `the_quantize_list_names_every_launch_quantization` (clippanel.rs: every value a Live Set can give, and three picked from the menu)

`src/clippanel.rs:758`: The Quantize list lacks those values and `quant_name` falls back to "Global", but `quant_beats` in `src/als.rs` gives them to clips from Live Sets. Example: Open a Live Set with a clip set to launch on 8 Bars. The panel reads Global, yet the clip waits for the next 8-bar line however the Set's quantization is changed.

**Fix:** Use the control bar's `LAUNCH_QUANTS` plus Global here, and show any other value as a number.

### - [x] 1301. The Auto Pan's display shows the wrong speed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:00 UTC. The display asks the device's own rule (`auto_pan::lfo_hz`, now one function for both) with the tempo and time signature at the playhead
- **To verify:** `the_auto_pans_display_says_the_speed_heard` (devview.rs: default, another Duration, linked at 60 BPM, linked in 3/4)

`src/devview.rs:626`: It takes Rate / 60 as cycles per second, but the device also divides by Duration (1 Bar by default) and uses the song's tempo when Link to Tempo is on. Example: Add an Auto Pan with its default settings in 4/4. The display says 2.00 Hz and its cursor runs at that speed, while the sound pans at 0.5 Hz. With Link to Tempo on, turning Rate changes the display but not the sound.

**Fix:** Work out the display's rate as `lfo_hz` in the device does, with the tempo that `device_display` already receives.
