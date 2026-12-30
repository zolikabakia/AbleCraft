# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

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

### - [x] 1084. During Rescan, a loaded VST3 plug-in from a Set made on another system still reads as missing and its controls stop working (#912's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. The remembered table is kept under the id that was asked for as well as the one the host gave. #912's fix compared the ids exactly, so a Set's id in the other byte order never matched.
- **To verify:** `plugins::info_seen_tests::a_table_is_kept_under_the_id_asked_for`

`src/plugins.rs:668`: `info_seen` compares ids exactly, but the host returns the plug-in's local id when the Set names the class in the other byte order. The remembered table is therefore never found under the Set's id. Example: A Set saved on macOS with a VST3 plug-in is opened on Windows and plays. The person clicks Rescan Plug-Ins: while it runs, `info(id)` misses the cache and returns `None`, so the device shows as missing and its knobs don't respond until the scan ends.

**Fix:** Remember the table under the requested id as well, or compare with `same_plugin`.

### - [x] 1085. Keyboard shortcuts used in a plug-in's window also play notes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `plugkeys::shortcut_held` and `note_key`: no note starts while Ctrl, Alt or Win is down; notes held end as before.
- **To verify:** `plugkeys::shortcut_tests::a_shortcut_in_a_plug_ins_window_plays_no_note`

`src/plugkeys.rs:43`: `key_down` reads each note key from the system without looking at Ctrl, Alt or the Windows key, and its caller `plugin_window_keys` (src/app.rs) doesn't check them either. Example: The computer MIDI keyboard is on and a synth's editor is in front. The person presses Ctrl+S or Ctrl+A in the plug-in: S or A also plays a note on the selected track, and is recorded if recording is on.

**Fix:** Start no new note while Ctrl, Alt or Win is held, checked with `GetAsyncKeyState`; key releases must still end held notes.

### - [x] 1139. A script that is still running when another Set is opened replaces that new Set with the old one when it ends (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `replace_song` stops the running script first, and says so in its output.
- **To verify:** `scriptview::tests::opening_another_set_stops_the_script`

`src/app.rs:4359`: `replace_song` neither stops the run nor bumps `edit_gen`, and `script_finish` (src/scriptview.rs:404) checks only `edit_gen` and `change_pending()`. Example: Start a script that takes several frames, then use File > Open on B.able. When the script ends, the edited copy of Set A becomes `song` while `path` is B's file, so Ctrl+S writes Set A over B.

Also found by the review of part 6b (`src/scriptview.rs:404`): Opening another Set while a script runs lets the script overwrite the newly opened Set. The check at the end of a run compares only `edit_gen` and `change_pending()`, but `App::replace_song` (New, Open, demo, template) raises only `set_gen`, clears the pending flags and leaves the run going. Fix: stop the run in `replace_song`, or keep `set_gen` at the start of the run and refuse to apply when it differs; add a test that opens a Set mid-run. Example: The person starts a script that takes a few seconds and edits the Set, then opens song B before it ends. B is put in place with `edit_gen` unchanged and nothing pending. When the script ends, `self.song` becomes the old Set A plus the script's edits, while `self.path` is B's file. The next Ctrl+S writes A over B's file.

**Fix:** Stop the run in `replace_song`, or record `set_gen` at the start and compare it in `script_finish`.

### - [x] 1140. Freezing an armed track leaves it armed, with no Arm button shown to switch it off, and what it then records is lost (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. Freezing disarms the track, a track can't be frozen while it records, and a frozen track can't be armed (#1081's rule).
- **To verify:** `app::app_tests::a_frozen_track_is_never_armed`

`src/app.rs:5397`: `freeze_track` never clears `arm` and turns the track into an audio track, so with Record on it records from the sound card. `place_audio_takes` (line 7074) then places the take with no frozen check, and `keep_frozen_clips` puts the old clips back. Example: Arm a track with clips, freeze it, press Record and play, then stop. The track records an audio take, the message says it was recorded, and the take is removed again because the track is frozen.

**Fix:** Clear `arm` when freezing, and have recording and take placement skip frozen tracks.

### - [x] 1141. Inserting, deleting or otherwise moving scene rows while an audio track records into a Session slot puts the take in the wrong slot, and it can replace another clip (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:14 UTC. The engine follows the slot being recorded into by its scene's id each time it gets a Set, whatever moved the rows; with the scene gone, or another clip in the slot, the take goes into the track's next free slot (`place_slot_take`), never over a clip.
- **To verify:** `engine::cycle14_tests::a_slot_recording_follows_its_scene`, `app::app_tests::a_take_never_replaces_another_clip`

`src/app.rs:2839`: The engine keeps the recording slot as a row number in `slot_rec`; `insert_scene` and `delete_scene` move the slots, the mappings and the Jump actions but not that number, and `place_slot_take` writes to it without looking. Example: Record into scene 3 of an armed audio track, click the track's clip in scene 1 and choose Insert Scene. The clip from scene 2 is now in row 3, and when the recording ends the take replaces it.

**Fix:** Remap `slot_rec` with the rows, or finish the take first.

### - [x] 1142. Cutting several picked Arrangement clips with Ctrl+X removes them all but keeps only one to paste (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Cut takes away only the clip it put on the clipboard (`delete_arr_clips`); the others picked stay.
- **To verify:** `app::picked_things_tests::cut_takes_only_the_clip_it_copied`

`src/app.rs:5137`: `copy(true)` puts the focused clip on the clipboard and then calls `delete_selected`, which deletes every Ctrl+clicked clip. The slot-block case above it guards against this, but the Arrangement case does not. Example: Ctrl+click three Arrangement clips, press Ctrl+X, move the insert marker and press Ctrl+V. One clip comes back and the other two are gone unless the cut is undone.

**Fix:** Delete only the clip that was copied, or put all the picked clips on the clipboard.

### - [x] 1143. Double-clicking a warp marker does not remove it, although its hint says it does (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. The waveform's own click target lies under the warp markers now, so they get their double-clicks.
- **To verify:** `detail::editor_use_tests::a_double_click_takes_a_warp_marker_away`

`src/detail.rs:1550`: In `audio_editor` the full-size click target `warp_bg` is registered after the marker handles, and egui gives a click to the widget registered last, so the marker's `double_clicked()` is never true. Example: Open a warped audio clip and double-click a warp marker. A marker on the sixteenth grid stays; for one off the grid, a second marker is added at the nearest sixteenth.

**Fix:** Register `warp_bg` before the marker loop, as was done for the group fold button (#926).

### - [x] 1144. Letting go of Alt before the mouse button while bending a clip envelope makes an unrelated point jump to the pointer (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. A drag in a clip envelope stays what it was when it began (bending or moving a point), and is forgotten when it ends.
- **To verify:** `detail::editor_use_tests::letting_go_of_alt_while_bending_moves_no_point`

`src/detail.rs:1426`: `clip_envelopes_edit` keeps the last dragged point's number in `cenv_drag` for ever, and once Alt is up the `dragged() && !alt_edit` branch uses that old number. Example: Add or drag point 1 in an envelope, then Alt+drag the line between points 3 and 4 and release Alt first. Point 1 takes the pointer's value and moves as far towards it as its neighbours allow.

**Fix:** Remove `cenv_drag` when a drag stops, and keep the mode chosen when the drag began until it ends.

### - [x] 1145. The playhead over an unlinked clip envelope shows the wrong place (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. An unlinked envelope's playhead is the time since the clip started, in the envelope's own loop, as the engine plays it.
- **To verify:** `detail::editor_use_tests::an_unlinked_envelopes_playhead_runs_in_its_own_loop`

`src/detail.rs:1328`: `clip_envelopes_edit` calls `clip_playhead(sel, len)`, which returns the clip's own looped position capped at the envelope's length, while the engine plays the envelope at elapsed time modulo its own length (`AutoLane`, src/model.rs:895). Example: Unlink an envelope and set it to 4 beats in a 16-beat clip. The playhead crosses once, then sits at the right edge for 12 beats while the envelope loops three more times.

**Fix:** For an unlinked envelope, use the time since the clip started, modulo `unlinked`.

### - [x] 1146. With several Arrangement clips picked, a click outside the notes, or on the open clip's own note, can switch the editor to another clip (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Only a click the empty grid itself got goes to another picked clip's note.
- **To verify:** `detail::editor_use_tests::only_a_click_in_the_grid_goes_to_the_other_clip`

`src/detail.rs:2324`: The greyed-note test uses the raw click position against the whole note rectangle `nr`, which can run under the key column and the clip panel, and it ignores the focused clip's notes and any popup on top. Example: Pick two MIDI clips where the other one has a long note that starts left of the visible grid. Click a piano key or a clip panel control at that note's height: the editor jumps to the other clip and the picked notes are dropped.

**Fix:** Test `nr.intersect(grid_r)`, and only when the grid background received the click.

### - [x] 1147. Moving several notes with the arrow keys flattens a chord or phrase at the edge of the range, and moving back does not restore it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. One step for all picked notes, short enough for the first at its limit; an octave that doesn't fit isn't taken.
- **To verify:** `detail::editor_use_tests::arrow_keys_keep_a_phrases_shape`

`src/detail.rs:2718`: The key handler in `piano_roll` clamps each note to pitch 0..127 and start 0 on its own, and each press starts from the already clamped values. Example: Select notes at beats 0 and 1 with a one-beat grid and press Left, then Right. They end up together at beat 1. Shift+Up on a chord near the top likewise puts its notes on the same pitch.

**Fix:** Limit the step once for the whole selection so that every note moves by the same amount.

### - [x] 1148. Delete can remove a locator picked earlier instead of the track or device picked since (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. The selection counts its picks, and a locator picked before the last one is let go, so Delete is for what was picked last.
- **To verify:** `app::picked_things_tests::delete_leaves_a_locator_picked_before_the_track`

`src/app.rs:3296`: `delete_selected` takes `sel_locator` first whenever no clip is selected, and neither `pick_track_header` (line 5743) nor picking a device clears it. Example: In the Arrangement, click a locator, then a track's title or a device, and press Delete. The locator is deleted and the track or device stays.

**Fix:** Clear `sel_locator` whenever a track, device or lane is picked.

### - [x] 1149. A sample dropped in the empty band under the Arrangement's tracks makes a new track, but its clip goes into a Session slot instead of onto the timeline (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. A sample dropped in the band under the tracks goes on the new track's lane at that beat.
- **To verify:** `app::picked_things_tests::a_sample_in_the_empty_band_goes_on_the_timeline`

`src/app.rs:3965`: The Sample branch of `add_item` turns only `ArrLane` into a beat and drops the one in `NewTrackAt(beat)`, which the Clip branch handles. Example: In the Arrangement, drag a sample or a desktop audio file into the empty space below the tracks at bar 5. A new track appears with an empty lane, and the clip is only visible in the Session View.

**Fix:** Match `DropTarget::ArrLane(_, beat) | DropTarget::NewTrackAt(beat)`.

### - [x] 1150. A note being heard from the note editor can sound without end when the editor goes away (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. A note heard from the note editor is ended with the other stuck notes, every frame, whatever is on screen.
- **To verify:** `detail::editor_use_tests::a_heard_note_ends_when_the_editor_is_gone`

`src/app.rs:2392`: `release_stuck_notes` lets go of a held piano key (`pr_key`) but not of `pr_audition`, whose note-off is sent only inside `piano_roll`. Example: With the listen button in, hold the mouse on a note and press the key that switches views, then let go. The note editor is no longer drawn, so the note keeps sounding until a note editor is opened again.

**Fix:** End `pr_audition` there too, once its time is up or the mouse is let go.

### - [x] 1151. Capture MIDI loses the notes that are still held when it is pressed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Capture MIDI ends the held keys at that moment, and keeps what was played when there is nothing to capture.
- **To verify:** `app::picked_things_tests::capture_takes_the_keys_still_held`

`src/app.rs:2452`: `capture_midi` takes the whole `capture_buf` and makes notes only from pairs of key-down and key-up; keys still in `open` are dropped, and the buffer is not put back even when nothing was captured. Example: Play a phrase ending on a chord, keep the chord held and click Capture MIDI. The clip lacks the last chord. If only the chord was played, the message says to play something first and the take is gone.

**Fix:** End the held notes at the moment of capture, and restore the buffer when there is no phrase.

### - [x] 1152. Pasted notes ignore the insert mark set in the note editor (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. With no notes picked, notes are pasted at the insert mark.
- **To verify:** `app::picked_things_tests::notes_are_pasted_at_the_insert_mark`

`src/app.rs:5269`: A click on the empty grid clears the picked notes and sets `pr_insert`, but `paste` places notes only after the picked ones, or at beat 0 when none is picked; it never reads `pr_insert`. Example: Copy a few notes, click the grid at bar 3 so that the insert line shows there, and press Ctrl+V. The notes land at the start of the clip, on top of what is there.

**Fix:** With no notes picked, paste at `pr_insert`.

### - [x] 1153. A clip pasted into the Arrangement can land away from the insert marker (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. A clip is pasted at the insert marker itself.
- **To verify:** `app::picked_things_tests::a_clip_is_pasted_at_the_marker_as_long_as_it_plays`

`src/app.rs:5312`: `paste` rounds `start_marker` to the nearest quarter of a bar, whatever the grid is or if snapping is off. Example: With a 1/16 grid in 4/4, click at beat 2.75 and paste a copied clip. It starts at beat 3 and cuts away what lay there, instead of starting at the marker.

**Fix:** Paste at `start_marker` itself, which was already snapped when it was set.

### - [x] 1154. Pasting a clip in the Session View with a track title picked puts it into the Arrangement, out of sight (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. In the Session View, a paste with a track's title picked goes into its first empty slot.
- **To verify:** `app::picked_things_tests::a_paste_on_a_track_title_stays_in_the_session_view`

`src/app.rs:5306`: The `(_, _, TrackRef::Track(t))` arm of `paste` does not check the view, so it cuts away Arrangement clips under the insert marker and moves the playback position. Example: In the Session View, copy a clip, click another track's title and press Ctrl+V. No clip appears in the grid, but one now replaces what was in that track's Arrangement at the insert marker.

**Fix:** In the Session View, paste into the track's first empty slot, or ask for a slot.

### - [x] 1155. The Copy, Cut and Duplicate shortcuts shown in the device and track menus do not work on a picked device or track title (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Copy, Cut and Duplicate take the picked device, then the picked tracks (Duplicate a return too), and the Edit menu offers them.
- **To verify:** `app::picked_things_tests::the_shortcuts_take_the_picked_device_or_tracks`

`src/app.rs:5141`: `copy` handles only notes and clips and answers "Nothing selected to copy", and `duplicate_selected` (line 3466) ignores the picked device and return tracks. Example: Click a device's title and press Ctrl+C: nothing is copied. Press Ctrl+D with the device still picked: the whole track is duplicated.

**Fix:** Let both use the picked device, then the picked tracks, as `delete_selected` does.

### - [x] 1156. Bounce to New Track gives a clip at the wrong speed when the Set's tempo changes over time (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `bounce_piece` moves the tempo lane back with the piece, with the helper Consolidate used (`editops::tempo_from`).
- **To verify:** `app::app_tests::rendered_clips_play_what_was_heard`

`src/app.rs:5498`: `bounce_piece` moves the clip to beat 0 before rendering, while `render_track` keeps the tempo lane, so it is rendered at the tempo of the song's start. The result has Warp off, so it does not follow the tempo where it is placed. Example: The tempo lane goes from 120 to 90 BPM at bar 9. Bounce a MIDI clip at bar 9: the audio plays at 120 BPM and ends early against the other tracks.

**Fix:** Render the piece at its own place, or shift the tempo lane by the clip's start.

### - [x] 1157. Copy to Arrangement gives a clip that does not loop the wrong length when it has an End marker (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. One length for a clip put on the timeline (`model::once_len`): with Loop off, from its Start to its End marker; a dropped clip too.
- **To verify:** `app::picked_things_tests::a_clip_is_pasted_at_the_marker_as_long_as_it_plays`

`src/app.rs:3486`: `clip_to_arrangement` uses `c.length`, and so does pasting a Session clip into the Arrangement (line 5318), while the engine plays such a clip to `clip_end`. Example: A clip with Loop off has a length of 4 beats and its End marker at 8. It plays 8 beats in the Session View, but Copy to Arrangement places only the first 4.

**Fix:** With Loop off, use `clip_end(&c)` less the Start marker.

### - [x] 1158. A pasted clip can play with another groove than the one it was copied with (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. The clipboard keeps the Groove Pool its clips were copied with, and a paste (a clip, a track, Paste Time, a template's track) finds or adds each clip's own groove.
- **To verify:** `app::picked_things_tests::a_pasted_clip_keeps_its_own_groove`

`src/app.rs:5282`: A clip names its groove by its number in the Set's Groove Pool, the clipboard is kept when another Set is opened, and `remove_pool_groove` does not update it; `paste` uses the old number as it is. Example: Copy a clip that uses the first groove in Set A, open Set B, whose pool starts with a heavy swing, and paste. The clip plays with Set B's swing.

**Fix:** Keep the groove itself with the copied clip and find or add it in the pool on paste.

### - [x] 1159. A script's time edit (Insert, Delete or Paste Time) can be undone on frozen tracks when the script is applied (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. The run keeps its own Set to check frozen clips against (`Ctx::committed`), brought up to date after each command, so a time edit is judged once; the final hand-over doesn't check them again.
- **To verify:** `scriptview::tests::a_scripts_time_edit_moves_frozen_tracks_too`

`src/app.rs:1790`: `time_edit_settle` is used up by the first `repair_edit` on the script's copy, so the `settle_edits` in `script_finish`, or a later command in the script, compares with `committed` without it. `keep_frozen_clips` then puts the old render back. Example: A frozen track's render tail runs past the end of its original clips. A script inserts time in that tail: the other tracks move, the frozen one jumps back, and a false "frozen" notice shows.

Also found by the review of part 6b (`src/scriptview.rs:420`): A script's time edit is undone on a frozen track when the clips it moves lie only in the render tail (#1003 again, through scripts). `with_script_ctx` uses up `time_edit_settle` on the working copy, so when `script_finish` settles the result `keep_frozen_clips` sees an unexplained change and puts the track back. A later command in the same script triggers the same revert on the copy. Fix: remember in the run that a time edit was made, and set `time_edit_settle` for its later commands and for the final settle. Example: A frozen track's render is longer than its original clips. A script selects a range inside that tail and runs `edit.delete_time` or `edit.insert_silence`. All other tracks shift, but the frozen track's render is restored to its old place with the "frozen" notice, so it plays out of step with the song.

**Fix:** Keep the flag in the run and set it again before each later settle.

### - [x] 1160. A script that ends while the person is holding a drag replaces the Set under that drag (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. A script that ends while the person holds a drag waits, and is applied when they let go (`script_end`).
- **To verify:** `scriptview::tests::a_result_waits_for_the_persons_drag`

`src/scriptview.rs:404`: `script_start` checks `person_busy()`, but `script_finish` checks only `edit_gen` and `change_pending()`, so a drag that has not changed anything yet is missed, and `App::drag` holds places by number. Example: Press on an Arrangement clip and hold it still while a running script deletes an earlier clip on that track. The script is applied, and moving the mouse then drags a different clip.

**Fix:** Wait to apply until `!person_busy()`, or let go of the drag first.

### - [x] 1161. In a script, a command run after a tool edit can act on a different clip or track from the one selected (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Around each tool edit the script's picks are kept and found again by identity, with the same `selection_keys` and `restore_selection` as an assistant's edit; after each command `keep_selection` runs on the copy.
- **To verify:** `scriptview::tests::a_scripts_pick_stays_the_same_clip`

`src/scriptview.rs:331`: Tool edits go through `run.studio.run`, which does not find `run.ctx.sel` again by identity, while the normal MCP path does so with `selection_keys` and `restore_selection`. Example: A script selects track 0, clip 1, adds a clip at bar 0 of that track, then runs `edit.delete`. Clip number 1 is now the former clip 0, so the wrong clip is deleted.

**Fix:** Wrap this call in the same keep and restore; check with a script that adds a clip before the selected one.

### - [x] 1162. Paste Bounced Audio of a trimmed or split Arrangement clip pastes the whole source clip (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Paste Bounced Audio renders a copied Arrangement clip with `bounce_piece` and pastes it as long as the piece, as Bounce to New Track does (`bounced_place`); #783 had fixed only Bounce to New Track.
- **To verify:** `app::app_tests::rendered_clips_play_what_was_heard`

`src/app.rs:5680`: `paste_bounced_audio` takes only `clip` out of `Clipboard::Arr` and calls `bounce_clip`, so the piece's offset, length and fades are lost. Example: Split an 8-bar clip at bar 5, copy the right half and choose Paste Bounced Audio. The pasted audio starts from the beginning of the clip instead of bar 5.

**Fix:** Render `Clipboard::Arr` with `bounce_piece`, as Bounce to New Track does (#783).

### - [x] 1163. Add Point Here on an automation lane puts the point under the menu item instead of where the person right-clicked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Add Point Here uses the place the lane was right-clicked.
- **To verify:** `arrange::menu_delete_tests::add_point_here_is_where_the_right_click_was`

`src/arrange.rs:2445`: The menu reads `pointer.hover_pos()` at the moment the item is clicked. Example: Right-click a lane at bar 3 and choose Add Point Here from the menu that opens beside it. The point lands to the right of and below the spot, at another time and value.

**Fix:** Store the position on the right-click and use it, as the loop brace's menu does.

### - [x] 1164. With several tracks picked, Delete, Cut, Copy and Duplicate in the track menu act only on the one right-clicked, although right-clicking keeps them all picked (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. The track menu's Cut, Copy, Duplicate and Delete work on every picked track when the one clicked is among them.
- **To verify:** `app::picked_things_tests::the_track_menu_takes_every_picked_track`, `app::picked_things_tests::the_track_menus_delete_takes_every_picked_track`

`src/session.rs:1745`: `track_menu` passes the single `tr` to each, while the Del key and Group Tracks in the same menu use every picked track. Example: Ctrl+click three track headers, right-click one and choose Delete, which shows the shortcut Del. One track goes and two stay; pressing Del removes all three.

**Fix:** Use `selected_tracks()` when it contains this track, as the clip menu does for a picked block (#795).

### - [x] 1165. Save as Default Track on a frozen track saves an empty audio track as the default (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `default_track_of` saves the original a frozen track keeps.
- **To verify:** `app::app_tests::a_frozen_track_is_never_armed`

`src/session.rs:1926`: `freeze_track` clears the track's devices and sets its kind to Audio, and `save_default_track` stores that state instead of the kept original in `frozen`. Example: Freeze a MIDI track with an instrument and choose Save as Default Audio Track. The saved audio default is replaced, and new audio tracks take that track's colour and mixer settings with no devices.

**Fix:** Save from `t.frozen` when it is set, or disable the item on a frozen track.

### - [x] 1166. Actions that change nothing still add an undo step, mark the Set modified and clear Redo (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:26 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. One helper (`model::moved`) says whether a drag changed a value: the loop braces, the clip's markers, warp markers, arrow keys, key 0 and Quantize are edits only when something changed.
- **To verify:** `arrange::menu_delete_tests::the_loop_brace_held_still_is_no_edit`, `detail::editor_use_tests::a_loop_brace_held_still_is_no_edit`, `detail::editor_use_tests::arrow_keys_keep_a_phrases_shape`, `app::picked_things_tests::quantizing_what_is_on_the_grid_is_no_edit`

`src/arrange.rs:1082`: Here `LoopMove`, `LoopStart` and `LoopEnd` call `changed()` every frame without comparing. The same mistake is in the note editor's loop brace and markers (src/detail.rs:1999-2056), its arrow keys at the limits (src/detail.rs:2687, 2730), key 0 on an empty slot (src/app.rs:7449) and `quantize_selected` (src/app.rs:6040). Example: Undo an edit, then press on the loop brace and move it by less than a grid step, or press 0 on an empty Session slot. Nothing changes, but Redo is gone and the Set asks to be saved.

**Fix:** Call `changed()` only when a value differs, as #978 and #982 did.

### - [x] 1168. When a script ends, the person's view and selection jump back to where they were when it started (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Only what the script itself picked, or the view, grid or marker it changed, reaches the person at its end (`Chose`); else theirs stay as they are now, following their tracks, clips and scene by identity.
- **To verify:** `scriptview::tests::the_persons_picks_stay_unless_the_script_picked`

`src/scriptview.rs:414`: `script_finish` copies `sel`, `view`, `arr_sel`, `sel_scene` and `sel_locator` from the run's context even when the script never selected anything, and selecting or switching views does not raise `edit_gen`. Example: A script that takes 5 seconds is started from the Session View. Meanwhile the person switches to the Arrangement and selects a clip to work on. When the script ends the window flips back to the Session View with the old clip selected, so a Delete pressed at that moment removes the wrong clip.

**Fix:** Apply only the parts the script itself changed, and otherwise keep the person's current selection, carried over by ids.

### - [x] 1169. What a script did is judged by how many messages it collected, not by whether the Set changed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Whether a script changed something is told by comparing the Set before and after (`print_of`), not by its messages: nothing changed, no undo step and Redo kept; its selection is taken either way.
- **To verify:** `scriptview::tests::a_script_that_changes_nothing_adds_no_step`, `scriptview::tests::the_persons_picks_stay_unless_the_script_picked`

`src/scriptview.rs:410`: A script that only calls `app.select{...}` adds no message, so its selection is dropped, while `edit.copy` or `edit.select_all` counts as a change and commits an undo step in which nothing changed. Example: Running `app.select{track = 2}` reports "Done: 0 changes" and track 2 is not selected. Running `app.command('edit.select_all')` on a selected MIDI clip reports one change, marks the Set as unsaved, adds an empty undo step and clears everything that could be redone.

**Fix:** Apply the selection whenever the script made one, and commit a step only when the script's Set differs from the one it started with.

### - [x] 1170. Ctrl+C, Ctrl+X and Ctrl+V do nothing in the popped-out Script window (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. One helper hands a window's own Ctrl+C, Ctrl+X and Ctrl+V to its text field (`app::clipboard_keys`); the popped-out Script window and Console (their shared shell `console::popped_out`) and the second window call it too.
- **To verify:** `scripteditor::tests::clipboard_keys_reach_the_window_being_drawn`; a try-out in the popped-out window

`src/scripteditor.rs:149`: AbleCraft runs with `clipboard_shortcuts: false`, and only `handle_keys` turns those keys into clipboard events for text fields, reading the main window's input; the popped-out window has input of its own. The popped-out Console's search field is affected the same way. Example: The person clicks Pop Out, copies a script from a web page, clicks in the editor and presses Ctrl+V. Nothing is pasted. Selecting code there and pressing Ctrl+C or Ctrl+X does nothing either, while the docked editor works.

**Fix:** Do the same key-to-clipboard conversion inside each child window's closure before its text fields are drawn, ideally in one shared helper.

### - [x] 1171. Output that contains line breaks breaks the Script window's output list (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `script_out` keeps one output entry a line, each counted toward the most kept.
- **To verify:** `scriptview::tests::printed_line_breaks_are_rows`

`src/scripteditor.rs:271`: `show_rows` assumes each entry is one row high, but `print` text, tool answers and error messages are stored as one entry with their newlines and drawn as taller labels. Example: A script prints 50 texts of 10 lines each. The scroll area is sized for 50 rows instead of 500, so entries jump while scrolling and the end of the output, including the "Done" line, lies below the reachable area.

**Fix:** Split text at newlines in `script_out` (counting each line towards `MAX_OUTPUT`), or lay the list out with real heights.

### - [x] 1172. The error message pops up on the wrong line (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. The message's hover area is the marked row's own rectangle.
- **To verify:** `scripteditor::tests::the_error_shows_on_its_line_until_the_text_changes`

`src/scripteditor.rs:338`: The hover area uses `.nth(line - 2)` over rows that end in a newline, which is the row above the marked one for every line from 2 on. Example: A script fails on line 5, and line 5 gets the red mark and dot. Hovering over the red dot shows nothing, while hovering over the unmarked start of line 4 shows the error message.

**Fix:** Use the row at `line - 1` in `galley.rows` (nothing wraps here), or remember the marked row's rectangle in the loop above and use that.

### - [x] 1173. The red error mark stays at its old line number after the script is changed, so it points at innocent code (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. The error remembers which version of the text it is about (`marked_error`): any change of the text, by anyone, takes the mark away.
- **To verify:** `scripteditor::tests::the_error_shows_on_its_line_until_the_text_changes`

`src/scripteditor.rs:344`: The editing branch clears only `note`, not `script.error`; Use It and an assistant's `script_write` don't clear it either, and opening another script during a run lets the old run's error mark the new text. Example: A script fails on line 3. The person inserts two lines at the top while fixing it. The mark and its message stay on line 3, which is now a different, correct line, until the script is run again.

**Fix:** Clear or move the mark on every text change, and mark a run's error only if the document version is still the one that ran.

### - [x] 1174. Unsaved script text is thrown away without a question (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. An example, a saved script or a Save over another script of the same name asks in the window first when text would be lost (`Ask`); the unsaved script is kept on disk every few seconds and at closing (`script-draft.luau`) and is back at the next start.
- **To verify:** `scripteditor::tests::unsaved_text_is_not_thrown_away_unasked`

`src/scripteditor.rs:363`: Picking an example or a saved script calls `doc.replace` at once, Save silently overwrites another saved script of the same name, and the editor's text is not kept or asked about when AbleCraft closes. Example: The person writes a 100-line script, opens Saved to look at an example and clicks it. The script is replaced immediately with no warning. Likewise, typing the name of an existing script and clicking Save replaces that file.

**Fix:** Track whether the script differs from its saved form, then ask before replacing it, overwriting a different script or quitting, or keep the draft on disk.

### - [x] 1175. Some scripts listed in the Saved menu can't be opened, or open a different file (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. A listed script is opened, and saved back, by its real file name, checked to be a plain name (`listed`).
- **To verify:** `scripteditor::tests::a_listed_script_opens_by_its_real_name`, `scripteditor::tests::saved_scripts_come_back`

`src/scripteditor.rs:45`: `saved_in` lists every `.luau` file by its real name, but `read_in` passes that name through `file_name`, which drops characters such as dots and brackets and cuts it at 64. Example: A friend's `Fade (2).luau` is copied into the Scripts folder and shows as "Fade (2)". Clicking it looks for `Fade 2.luau` and reports that it could not be opened. If a `Fade 2.luau` exists, that other script is opened, or run with the play button.

**Fix:** Open a listed script by its actual file name, checking only that it has no path parts, or list only names that `file_name` leaves unchanged.

### - [x] 1176. A Rename dialog left open while a Set finishes loading renames something in the new Set (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:18 UTC. Opening another Set closes the Rename dialog.
- **To verify:** `app::picked_things_tests::rename_closes_when_another_set_opens`

`src/dialogs.rs:1153`: The dialog closes only when `edit_gen` changes, but `replace_song` raises only `set_gen` and does not clear `renaming`, whose target is held by position. Example: The person opens a large Set, which loads on a worker, and presses Ctrl+R on track 1 of the current Set meanwhile. The new Set arrives while the dialog is open. Pressing Enter gives the new Set's track 1 the name typed for the old one.

**Fix:** Also remember `set_gen` for the dialog, or clear `renaming` and `renaming_gen` in `replace_song`.

### - [x] 1177. Extract Chain puts its new track in the wrong place when groups are involved (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. Extract Chains places its new track by the groups' rule (`place_after`).
- **To verify:** `rackview::extract_place_tests::an_extracted_chain_keeps_to_the_groups`

`src/rackview.rs:751`: It calls `add_track(kind, ti + 1)` directly and never sets `group`, instead of using `place_after` as inserted and pasted tracks do (#545, #674). Example: A group track holds a rack, and the person picks Extract Chain on it. The new track lands between the group's header and its first member while belonging to no group. On a track inside a group, the extracted track drops out of the group, so its sound bypasses the group's effects and volume.

**Fix:** Take the position and parent group from `place_after(Some(ti))` and set the new track's `group`.

### - [x] 1178. Presets, grooves, tunings and Sets in a folder added to the browser can't be loaded (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. One place says what a file is by its extension (`browser::file_item`), used by Favorites, the User Library and added folders; both folder lists make their rows with `folder_rows`.
- **To verify:** `browser::folder_tests::files_in_folders_are_listed_as_what_they_are`

`src/browser.rs:1114`: The `folder:` list turns everything that isn't a kit into `BrowserItem::Sample`, though `scan_dir` also returns Preset, Groove, Tuning and Set files; the User Library list (line 871) does the same to `.scl` tunings. Example: The person adds a folder holding device presets; Settings says presets in these folders show in the browser. Double-clicking one tries to decode it as audio and only shows an error in the status line. A Scala file put in User Library > Tunings fails the same way when double-clicked under Places > User Library, though it works in the Tunings section.

**Fix:** Build the item by file type in one shared helper, as `file_row` already does for Favorites, and use it in both lists.

### - [x] 1179. The browser's All section hides samples that share a file name (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. All leaves out only what it already lists (by `fav_key`, a file by its path); samples of one file name show their folder.
- **To verify:** `browser::folder_tests::all_lists_every_sample_of_a_name`

`src/browser.rs:1003`: Its sample rows are named by file name only, and the clean-up at the end keeps one row per parent, name and icon, so every later file of that name is dropped. Example: The sample folder holds `808/Kick.wav` and `909/Kick.wav`. All lists one Kick.wav, and searching for "kick" there finds only that one. The other can't be reached from All, and nothing says that it was left out.

**Fix:** Remove duplicates by the item's identity (`fav_key`, which holds the file's path) instead of by name.

### - [x] 1180. Clicking an effect on a drum kit's return chain does nothing while the Pad Panel is hidden (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. The effect's window is drawn beside the Pad Panel's code, not inside it.
- **To verify:** `kitview::kit_return_fx_tests::a_returns_effect_opens_without_the_pad_panel`

`src/kitview.rs:610`: The return chains are drawn with the Chain List, but the window with the effect's controls is drawn only inside the `if d.show_pad_panel` block. Example: The person shows the Chain List, hides the Pad Panel and adds a reverb to Return A. No window opens, and clicking the reverb's chip only highlights it, so its controls can't be reached. Hiding the Pad Panel while an effect's window is open makes that window vanish too.

**Fix:** Move the effect window out of that block and place it by the kit's body when the panel is hidden.
