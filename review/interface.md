# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(206).md`](../ISSUES(206).md).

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

### - [x] 1578. Automation recorded by moving a control while the song plays is written at the transport's place, not where it is heard: with Delay Compensation's wait it lies that much late, as takes did before #1506/#1572 (older than this cycle; seen by reading only) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 13:24 UTC, commit `8729c07d` (Cycle 18 follow-up validation)
- **Fixed:** 2026-12-31 23:38 UTC. `write_rides`, `ride_frame` and `timeline_plays` (src/ride.rs) take the place from `RtView::heard`, which the engine publishes beside the transport's own (`Readout::heard`); a locator set while playing (`locator_beat`) too
- **To verify:** `ride::tests::a_move_is_written_where_it_is_heard`

`src/ride.rs:139`: Example: A track at -100 ms at 120 BPM: a filter opened by ear on beat 5 is written at beat 5.2.

**Fix:** Take the place from `Rt::heard` in `write_rides` and `ride_frame`.

### - [x] 1587. The first CLAP or VST3 plug-in used in each run freezes the window while every installed plug-in of that format is loaded, not just the one needed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:27 UTC. `plugins::reach`, asked before a host makes a plug-in or reads its controls: the saved list says which bundle the plug-in is in, and only that one is loaded (`know`, new in both hosts in `vendor/`). One that isn't there - moved, or not in the list - is looked for by a scan on a thread of its own, once, and waits for it as for the first scan. Runs without a window (`--export`, an assistant's own) may still wait for the host.
- **To verify:** `plugins::tests::a_plug_in_is_found_without_a_scan`, and the row in docs/TRY-OUTS.md (real plug-ins)

`src/plugins.rs:903`: `create` calls the host's `instantiate`, which runs a whole folder scan (`ensure_scanned`) when the host has none in memory. With a saved plug-in list no background scan runs at start, so that scan happens on the window's thread. Example: A person with 200 VST3 plug-ins and a saved plug-in list starts AbleCraft and opens a Set that uses one of them. `create` finds no scan running and calls the host, which loads all 200 bundles one after another before making the one plug-in. The window doesn't respond until that ends, and if a newly installed plug-in hangs while loading it never does.

**Fix:** Give the host the bundle's path from the saved list and load only that, or run the host's scan on the background thread first and let plug-ins wait for it, as they do for the first scan.

### - [x] 1593. Loading a kit into a Drum Kit plays the new samples with the old kit's pad settings (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:27 UTC. Load Kit puts the kit in place of everything on the pads (`Kit::put_in`), and the lanes and modulation of the effects that went go too, as with a device swapped out. The browser, the demo and the picture start use the same.
- **To verify:** `app::files_tests::a_kit_keeps_what_is_on_its_pads`

`src/detail.rs:697`: The Load Kit action takes what `library::load_kit` returns and replaces only `pads` and `preset`, so the old `pad_mix` (level, mute, tuning, choke) and the pads' effect `chains` stay on the same notes. Example: Slice to New MIDI Track of a clip transposed by -5 makes a Drum Kit with every pad tuned -5. The person then uses Load Kit on it and picks Core House Kit. All its drums play 5 semitones low. With a kit whose snare pad was muted, the new kit's snare is silent.

**Fix:** Clear `pad_mix` and the pad chains when a kit is loaded, and forget the automation of the devices removed with them, as a device swap does.

### - [x] 1611. Ctrl+L in the Session View can switch on and move the Arrangement loop to a time selection that isn't on screen (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Loop Selection takes a time selection only in the Arrangement View; in the Session View it loops the clip as it says.
- **To verify:** `app::interface_tests::loop_selection_takes_what_is_seen`

`src/actions.rs:110`: `loop_selected_clip` takes `arr_sel` first without looking at the view, and that selection outlives a switch to the Session View. The Edit menu offers Loop Selection for a time selection only in the Arrangement, but the shortcut skips that check; #1383 covered only the picked clip. Example: Select bars 5-8 in the Arrangement, press Tab to go to the Session View, pick a Session clip and press Ctrl+L. The song's loop is replaced by bars 5-8 and turned on with nothing on screen showing why, while the menu entry for the same command is greyed.

**Fix:** Use `arr_sel` here only when `self.view == View::Arrange`.

### - [x] 1612. Pressing Undo on a control surface while the song plays with Automation Arm on writes the undone volume or pan move into the track's automation (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `surface_act` writes a ride only for the acts that move a mixer value (Volume, Pan, its centre), not for Undo, Redo and the others.
- **To verify:** `app::interface_tests::a_surfaces_undo_is_no_move`

`src/app.rs:7267`: `surface_act` runs `write_rides(&before)` after every action, and it takes the change made by `Act::Undo` for a hand on the fader. Example: Automation Arm is on and the timeline plays. Move a track's volume on screen, then press Undo on the surface. `undo()` puts `volume_db` back, `write_rides` sees `volume_db != before` and starts a ride that writes the volume lane. The next commit keeps that lane as a new step, so the Undo leaves automation nobody drew and Redo is cleared.

**Fix:** Write rides only for the volume and pan actions, not for Undo.

### - [x] 1613. Recordings that could not be written to disk in one Set stay pending after another Set is opened (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `replace_song` clears the takes that couldn't be written and their note with the Set they belong to, for New, Open and an assistant's alike.
- **To verify:** `app::interface_tests::a_take_with_no_file_goes_with_its_set`

`src/app.rs:4901`: The new, unchanged Set then counts as modified. `replace_song` (with `forget_recording`, 5005) never empties `unsaved_takes` or `take_note`. Example: A take can't be written because the disk is full or the folder is gone. Choose New or Open, then Don't Save. The fresh Set still asks "Save changes?" on New, Open and Quit, saving it is reported as not saved while the disk keeps failing, and the discarded take of the old Set is tried again every 30 seconds.

**Fix:** Clear both in `replace_song`.

### - [x] 1614. Dragging a time selection in the Arrangement while the song plays makes playback jump to the start of the selection (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. A time selection moves the insert marker through `move_insert_marker`, which goes there only while the song is stopped: dragged and carried on with the arrow keys.
- **To verify:** `app::interface_tests::a_time_selection_lets_the_song_play_on` (both ways, playing and stopped)

`src/arrange.rs:1270`: The end of the drag calls `set_position(a)`, which moves the playing song. `move_insert_marker` was made for this case (#1557). Moving a selection with the arrow keys does the same (src/app.rs:7094). Example: The song plays at bar 40. Drag a selection over bars 5 to 8 to copy them. On release `set_position` calls `engine.locate(16.0)` and the song jumps from bar 40 to bar 5. Select Track Content (src/session.rs:1887) already uses `move_insert_marker`, so there the song plays on.

**Fix:** Call `move_insert_marker` in both places.

### - [x] 1615. Group on a device silently stops the modulation on it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `engine.rs` `modulate` finds its target at any depth, Map names the devices inside racks, and a modulator itself is no longer put in a rack (nothing runs it there).
- **To verify:** `app::interface_tests::a_modulator_reaches_into_racks`

`src/detail.rs:235`: The device moves into a rack, but `modulate` (src/engine.rs:2964) looks for its targets only among the track's own devices, and it is called only for modulators that sit on the track itself (6982). The Map button (749) looks there too, so it reads "Map" and offers no Unmap All, though the mapping is still kept. Example: An LFO on a track is mapped to an Auto Filter's cutoff. Choose Group in the filter's menu. The filter now sits in a rack's chain with the same id, `t.devices.iter().find` doesn't find it, and the cutoff stops moving without a word. Grouping the LFO itself also stops it, because nothing runs modulators inside a chain.

**Fix:** Find targets inside racks in both places, and don't offer Group on a modulator.

### - [x] 1616. A clip dragged over a neighbouring track and back to its own leaves its automation behind, although Lock Envelopes is off (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The points stay noted, at their home places, while the clip is over another track, and follow again once it is back (`arr_move_from`).
- **To verify:** `arrange::menu_delete_tests::a_clip_back_from_another_track_takes_its_automation`, and the older `a_clip_gone_to_another_track_puts_the_automation_back` beside it

`src/arrange.rs:1051`: Crossing into the other lane calls `put_back_clip_automation`, which empties `arr_move_auto`, so nothing follows the clip for the rest of the drag. Example: A clip at bar 1 has volume points under it and Lock Envelopes is off. Drag it right, let the pointer stray one lane down, come back up and drop it at bar 9. The clip lands at bar 9 and its volume points stay at bar 1. The same drag without the detour moves them.

**Fix:** Keep the points with their home places until the drop, and let them follow again when the clip is back on its first track.

### - [x] 1617. Clicking a key beside the note editor does not select the notes of that pitch; only a drag or a long press does (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The key column takes its click when it is let go, whether the press had sounded the key or not.
- **To verify:** `app::interface_tests::a_click_on_a_key_picks_its_notes`

`src/detail.rs:2280`: The press frame sets `pr_key` and `pr_key_heard` (2328-2329), even with Preview off. On release `quick_click` is therefore false, and the selection at 2292 needs `drag_started()` or `quick_click`. Example: Open a MIDI clip with several C3 notes and click the C3 key normally, with press and release in different frames. `held_key` is `Some` on the release frame, so `quick_click` is false, and the pointer never moved, so `drag_started()` is false too. Nothing is selected, although the comment says pressing a key selects every note of that pitch.

**Fix:** Select on the press or on `kresp.clicked()`, and keep `quick_click` for the sound only.

### - [x] 1618. Recording audio into a Session slot from a stopped transport can be cancelled at once, while the status says "Recording into the slot" (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `audio_input_tick` asks the engine whether the song plays, not the picture of the frame before.
- **To verify:** `app::interface_tests::a_slot_take_outlasts_a_late_screen`

`src/app.rs:7757`: `audio_record_into_slot` starts the engine, but `audio_input_tick` ends every slot take when `rv.playing` is false. That is the screen's copy, and `play()` does not publish it. Found by reading, not reproduced. Example: The transport is stopped and the sound card uses a large buffer. Click the record button of an empty slot on an armed audio track. If no audio block is published before the next frame's `read_engine`, `rv.playing` is still false, `finish_slot_take` removes the take, and nothing is recorded while the song plays on.

**Fix:** Decide on `engine.lock().playing`.

### - [x] 1619. After picking a device with Left or Right in the Device View, Delete, Copy, Cut and Duplicate can act on the selected clip and not on the highlighted device (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. One way to pick a device, `pick_device`, for the arrow keys and Hot-Swap too: it takes the focus Delete goes by.
- **To verify:** `app::interface_tests::a_device_picked_by_key_is_what_delete_takes`

`src/app.rs:7029`: The arrow keys call `sel.set_device` without letting the clip go, as `pick_device` does (#1269), and those commands look at the clip first. `start_hot_swap` (4088) does the same. Example: Select a clip, click an empty part of the device chain so that it has the keys, press Right to highlight a device, then press Delete. The clip is deleted and the highlighted device stays.

**Fix:** Use `pick_device` in both places.

### - [x] 1620. The picked choice of a segmented control becomes unreadable while the pointer is on it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `craftui::selected_hover` mixes a hover colour craft-ui accepts in every theme.
- **To verify:** `craftui::tests::every_theme_makes_a_craft_theme`

`src/craftui.rs:115`: The craft theme sets `state.selected_hover` to `SEL()` (the light selection colour) but `text.on_selected` to `TEXT()` (light grey), and craft-ui's Segmented fills a hovered picked segment with the first and writes its label in the second. Example: In AbleCraft's own theme, open Settings and rest the pointer on the picked segment of Graphics, Count-in or Record quantization (or Bit depth in Export). The fill turns (144,224,232) under (212,212,212) text, about 1:1 contrast, so the label vanishes.

**Fix:** Derive `state.selected_hover` from `SELROW()` (a small step lighter), or pick a colour that `text.on_selected` reads on.

### - [x] 1621. Extract Chain silently loses the automation and macro control of the chain's devices (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The lanes of the devices taken go to the new track with them. Zones, macros, modulators and clip envelopes that no longer reach them are named in the message.
- **To verify:** `app::interface_tests::an_extracted_chain_keeps_its_automation`

`src/rackview.rs:725`: `extract_chain` moves the devices to a new track but not the old track's lanes that target them, and `remove_chain` (line 335) drops the chain's macro mappings. The message names only lost zones. Example: A rack chain holds a filter whose Frequency is automated in the Arrangement and mapped to Macro 1. After Extract Chain the lane is still on the old track, where it drives nothing, and Macro 1 no longer moves the filter. The filter stays at its stored value and the status says nothing about it.

**Fix:** Move the lanes whose target is one of the moved devices to the new track, and name the dropped macro mappings in the message.

### - [x] 1622. Edit > Duplicate is greyed out for things the command can duplicate (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The menu's Duplicate and Delete are offered for what the keys act on (a picked scene or device, a return track), and a press on a menu leaves the focus where it was (`pressed_in_views`).
- **To verify:** `app::interface_tests::the_edit_menu_takes_what_its_keys_take`

`src/menus.rs:416`: It is enabled only for a clip or a regular track, but `duplicate_selected` also handles a picked scene, a picked device on Main or a return, and a return track. Edit > Delete at line 420 also misses a picked scene when Main or a return is selected. Example: Select Return A, or a device on the Main track, and open the Edit menu: Duplicate is grey, while its keyboard shortcut makes the copy. With Main selected and a scene picked, both Duplicate and Delete are grey although `duplicate_selected` and `delete_selected` act on the scene.

**Fix:** Enable Duplicate for a picked device, a return track and the scene in hand, and add the scene in hand to Delete.

### - [x] 1623. Places at the bottom of the browser's sidebar can't be reached when they don't fit (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The sidebar is a scroll area; a place reached with Tab is brought into view.
- **To verify:** `app::interface_tests::the_last_place_can_be_reached`

`src/browser.rs:1286`: The sidebar stacks Collections, Library, Places, the person's folders and Add Folder from the top down, clipped to the panel, with no scrolling. Example: On a small window, or with a tall detail area or many added folders, the last folders and "Add Folder..." fall below the clip. They are neither drawn nor clickable, so those folders can't be opened or removed from the sidebar.

**Fix:** Scroll the sidebar (the wheel over it, or a ScrollArea) when its entries are taller than the panel.

### - [x] 1624. Added folders don't show up under Samples, though the Sound Libraries window says they do (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Samples lists the files of the added folders too, each once.
- **To verify:** `app::interface_tests::added_folders_are_in_samples`

`src/browser.rs:2100`: The "Samples" section (line 917) lists only the Settings sample folder and the Core Library, never `prefs.places`. The section's empty note (line 942) also tells the person to use File > Add Folder to Browser, which doesn't fill it. Example: Add a folder of WAV files with File > Add Folder to Browser, then open Samples: none of its files are listed. They are only under the folder's own entry in Places.

**Fix:** Add the added folders' samples to the Samples rows, or correct both texts.

### - [x] 1625. Nudging a drum pad's Transpose can jump it by up to two octaves (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The knob's range is the pad's, 48 semitones either way.
- **To verify:** `app::interface_tests::a_far_tuned_pad_is_nudged_from_where_it_is`

`src/kitview.rs:675`: The knob covers -24 to +24 semitones, but imported pads are kept at up to -48 to +48 (`als.rs` 1147), and the knob's position is clamped before the drag is applied. Example: Import a Live Set whose drum pad is tuned to -36 st and drag the pad's Transpose knob up slightly. The pad goes from -36 to about -23 instead of -35.

**Fix:** Give the pad Transpose knob the -48 to +48 range.

### - [x] 1626. The status bar's Clip Overview shows the wrong part of the sound for an audio clip that uses only part of its file (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The overview draws the clip with `arrange::draw_clip_body`, from its start to its end.
- **To verify:** `app::interface_tests::the_clip_overview_shows_the_clips_own_sound`

`src/controlbar.rs:1161`: The waveform is drawn from the whole file's peaks across the strip, while the playhead is placed as a fraction of the clip's length. Example: A 4-beat clip taken from a 3-minute recording shows all 3 minutes squeezed into the strip. While it plays, the line sweeps across the whole recording every 4 beats, over audio that isn't sounding.

**Fix:** Draw only the peaks between the clip's start and end in the file, on the same beat axis as the playhead.

### - [x] 1627. The Auto Pan's display draws the wrong wave for five of its seven Waveform choices (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `fx::auto_pan_wave` gives the picture the wave the Auto Pan plays for its own numbering.
- **To verify:** `app::interface_tests::the_auto_pans_display_draws_what_is_heard` (all seven, against the device)

`src/devview.rs:643`: It passes the choice, cut to 3, to `fx::lfo_value`, whose numbering is different (2 is a falling saw, 3 a square) from the Auto Pan's own (2 Square, 3 Saw Up, 4 Saw Down, 5 Half Sine, 6 4 Step Triangle). Example: Set Waveform to Square: the display shows a falling saw. Set it to Saw Up, Saw Down, Half Sine or 4 Step Triangle: each shows a square wave, while the sound follows the chosen shape.

**Fix:** Draw the wave with the device's own `wave_at` from soundcraft-dsp's `auto_pan`.

### - [x] 1628. The Clip Overview cuts off a clip that plays past its loop length (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `overview_len`: as far as the clip plays, for the notes, the sound and the playhead alike.
- **To verify:** `app::panel_tests::the_overview_reaches_a_clips_own_end`

`src/controlbar.rs:1156`: Both the notes and the playhead (line 326) are scaled to `c.length`, but a clip with Loop off plays to its End marker, which can lie further on. Example: A MIDI clip with Loop off, a length of 4 beats and End at beat 16 shows only its first bar of notes. The playhead reaches the right edge after 4 beats and stays there for the other 12.

**Fix:** Scale the overview to the larger of `c.length` and `clip_end(c)`.

### - [x] 1629. Hiding a filter group from the browser's menu leaves its picked tags active in the count (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `drop_hidden_tags` in all three places that hide a group: Hide All, a group's check box and its heading's menu (which had it).
- **To verify:** `app::panel_tests::a_hidden_filter_group_filters_nothing`

`src/browser.rs:1250`: "Hide All Filter Groups" and the per-group checkboxes (line 1262) only change `hidden_tag_groups`, whereas the group title's own Hide (line 1542) also clears its tags. Example: Pick the tag Drums: Kick, then untick the Drums group in the menu. The list is no longer filtered, but the Results bar still says "1 Filter". Ticking the group again brings the old filter back.

**Fix:** Remove the hidden groups' tags from `browser_tags` in both places.

### - [x] 1630. Slicing a long sample merges everything after the 92nd slice into one, without saying so (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `slice_zone` cuts at every slice first and then keeps those that have a key; how many were left out is said in the status line.
- **To verify:** `app::panel_tests::slices_past_the_last_key_are_named`

`src/zoneview.rs:47`: `slice_zone` truncates the cuts to the keys left above C1, and the last slice's end is then the end of the sample. Example: Slice an 8-bar 4/4 loop at 1/16 (128 slices). Keys 36 to 126 play one sixteenth each, and key 127 plays the remaining 37 sixteenths as one long sound. The status only gives the number of zones.

**Fix:** End the last kept slice at the next cut, and say in the status that the rest didn't fit on the keys.

### - [x] 1631. Dragging the S or E flag makes the region jump when Sample Start is above Sample End (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Each flag moves the control whose value it stands at.
- **To verify:** `app::panel_tests::a_flag_moves_the_end_it_stands_at` (both flags, both ways round)

`src/grainview.rs:286`: The flags are drawn at the smaller and larger of the two values (line 182), but S always edits `region_start` and E always edits `region_end`, limited by the other's unswapped value. Example: Set Sample Start to 80 % and Sample End to 30 % with the knobs or automation. S is drawn at 30 %; moving it slightly sets Sample Start to 29.5 %, so the region shrinks from 30-80 % to 29.5-30 %.

**Fix:** When the two are swapped, tie each flag to the control whose value it is drawn at.

### - [x] 1632. Cycle Blend doesn't say when a source's sample file is missing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The Cycle Blend draws `missing::draw_missing_audio`, as a kit's pad does.
- **To verify:** `app::panel_tests::a_blend_names_its_missing_file`

`src/zoneview.rs:342`: `blend_view` treats a zone whose audio couldn't be loaded like an empty one and shows "Drop a sample for source A". The drum kit names the missing file (`missing::draw_missing_audio`, kitview.rs 666). Example: Open a Set whose Cycle Blend sample was moved. The source looks as if nothing had ever been loaded, so the person doesn't learn which file to find.

**Fix:** When the zone has a path but no data, draw the missing-audio notice with that path.

### - [x] 1633. The manual's search never looks in the Device Reference (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `docs::search` takes the Device Reference too; it is listed after the chapters. Searched only when the words change.
- **To verify:** `app::panel_tests::the_manuals_search_covers_the_device_reference`

`src/help.rs:135`: `docs::search` goes through `CHAPTERS` only, and the reference is a separate generated page, so a word found only there gives "Nothing found". Example: Open the manual and search for a device control's name that no chapter mentions. It says "Nothing found", although the control is in the Device Reference listed just below the search box.

**Fix:** Also search the generated reference text and list Device Reference as a hit.

### - [x] 1634. Fit to Scale can leave two identical notes on top of each other (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. One `clippanel::fit_to_scale` for the panel's button and the command for the whole clip: a note moved onto another one goes, and the selection keeps its notes.
- **To verify:** `app::panel_tests::fitting_to_the_scale_doubles_no_note` (both ways)

`src/clippanel.rs:905`: Each note is snapped by itself, so two notes of a chord a semitone apart can land on the same pitch at the same start, and nothing removes the double. Example: In C major, a chord holding both C and C# is fitted to the scale and C# snaps onto C. The clip then holds two C notes at the same time, which look like one and need deleting twice.

**Fix:** After snapping, drop notes that now share pitch and start with another, as Add Interval avoids adding them.

### - [x] 1635. Running a saved script from the list can do nothing without a word (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `script_go`: why a run can't begin is said in the window for Run, Try and a saved script.
- **To verify:** `scripteditor::tests::a_run_that_cannot_begin_says_why`

`src/scripteditor.rs:513`: The result of `script_start` is thrown away (`let _ =`), and its early refusals (a script already running, or the person in the middle of a drag) write nothing to the output. Example: Choose a saved script's run button with unsaved text in the editor, so the Replace question appears. If a script has been started meanwhile (for example by an AI assistant), answering Replace opens the saved script but doesn't run it, and no reason is shown.

**Fix:** Put the returned error in `script.note`, as the Run button does.

### - [x] 1636. A newly opened script shows the previous script's result (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `script_put` clears the result with the error.
- **To verify:** `scripteditor::tests::a_new_script_has_no_result_yet`

`src/scripteditor.rs:212`: `script_put` clears `error` and `note` but not `result`, and the status line (line 323) falls back to `result`. Example: Run a script that fails, then open an example. The line under the example still reads "Failed: ... Nothing was changed.", as if the example had failed.

**Fix:** Set `self.script.result = None` in `script_put`.

### - [x] 1637. The question before replacing a saved script can name a script that doesn't exist (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `Ask::SaveOver` holds the name the script is saved under.
- **To verify:** `scripteditor::tests::saving_over_names_the_script_there`

`src/scripteditor.rs:144`: It shows the name as typed, while the check and the write use the cleaned name from `save_name`. Example: With a saved script "Fade 3", save another as "Fade (3)". The question says there is another script called "Fade (3)", but the one it replaces is "Fade 3".

**Fix:** Keep the cleaned name in `Ask::SaveOver` and show that.

### - [x] 1638. Dragging a short looped clip's End down can make it longer (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The End field is held at its shortest or where it is, whichever is less. With Loop off the same happened a little before the start marker: fixed with it.
- **To verify:** `app::panel_tests::a_short_clips_end_never_grows_downwards` (Loop on and off)

`src/clippanel.rs:465`: With Loop on the new length is held to at least a quarter of a bar, even when the clip is already shorter than that. Example: A looped clip in 4/4 is 0.5 beats long. Dragging its End field down one step sets the length to 1 beat, twice as long.

**Fix:** Use a floor no higher than the present length, or only the `loop_start + 0.25` floor.

### - [x] 1639. Changing the Autosaves folder in Settings doesn't move this run's autosaves, and nothing says so (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Settings say that the folder is used from the next start, and where autosaves go until then. This run keeps its folder on purpose: its copy and its lock are there.
- **To verify:** `app::panel_tests::a_new_autosaves_folder_waits_for_the_next_start`

`src/dialogs.rs:677`: `set_locations` records the new folder, but `self.recovery` keeps the store opened at start. The note below the choices speaks only of the Core Library. Example: Pick another Autosaves folder because the old drive is being removed. The page still says "Autosaves go to" the old folder, and this run's copies keep being written there.

**Fix:** Open the recovery store again in the new folder, or say that the change takes effect at the next start.

### - [x] 1640. The MIDI Mappings window asks for a restart that isn't needed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The MIDI Mappings window has the Rescan button itself and no longer asks for a restart.
- **To verify:** `app::panel_tests::the_mappings_window_looks_again_itself`

`src/dialogs.rs:70`: With no MIDI input it says to connect a controller and restart AbleCraft, though Settings has Rescan MIDI Inputs. Example: Open MIDI Map with no controller connected, then plug one in. The person follows the text and restarts AbleCraft, closing their Set, when a rescan would have found it.

**Fix:** Name the rescan in the text, or put a Rescan button there.

### - [x] 1641. Locate Missing Samples reports success when nothing was missing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. It says that none are missing.
- **To verify:** `app::panel_tests::nothing_missing_is_said`

`src/browser.rs:2255`: File > Locate Missing Samples is always enabled, and `relink_from` words every result with no samples left missing as "Found all N". Example: Use the command on a Set with all its samples and pick a folder. The message is "Found all 0 missing samples."

**Fix:** When both counts are 0, say that no samples are missing.

### - [x] 1642. Every audio file under Current Project is tagged as WAV. The rows get a fixed Format tag "WAV"; check whether `wav_files_cached` also returns the other audio types AbleCraft reads (`is_audio_ext`) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The Format tag is the file's ending.
- **To verify:** `app::panel_tests::a_files_format_is_its_own`

`src/browser.rs:1125`: Example: A Set's folder holds FLAC or MP3 files. They are listed with the Format tag WAV, so filtering by WAV shows them and there is no tag for their real format.

**Fix:** Take the Format tag from the file's extension.

### - [x] 1643. The recovery question reads wrongly for one minute, hour or day (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. One minute, hour or day is said as one.
- **To verify:** `app::panel_tests::one_minute_is_one_minute`

`src/dialogs.rs:265`: The unit is always plural. Example: Start AbleCraft 90 seconds after a crash. The question says "Autosaved 1 minutes ago."

**Fix:** Use the singular when the number is 1.

### - [x] 1644. On macOS the system menu bar never greys or ticks anything (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The in-window menus are asked what they show (`App::menus_say`, nothing drawn) as a menu of the system's bar opens, and craft-menu's `apply_state` greys, ticks and words its items by it. With no menu open every shortcut goes through.
- **To verify:** `menubar::tests::the_system_bar_shows_what_the_window_menus_show` and `every_item_finds_its_entry`, with a stand-in for macOS' bar; on a Mac: docs/TRY-OUTS.md

`src/menubar.rs:60`: The model is built once in `install`, with every item enabled and unticked, and `commands_chosen` only polls it; craft-menu's per-frame `apply_state` is never called. Example: On a Mac, open File: Close Window looks available, but choosing it does nothing, because `run_command` has no case for it. In View, Browser and Mixer show no tick whether they are open or not.

**Fix:** Update the enabled and ticked states each frame from the same conditions as the in-window menus.

### - [x] 1645. Scrolling a rack's chain list or a sampler's zone list with a trackpad races to the end (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. One `widgets::wheel_notches` for the pads, a kit's chain list, a rack's chains and a sampler's zones.
- **To verify:** `app::panel_tests::a_swipe_scrolls_by_its_length` (a rack's and a kit's list)

`src/widgets.rs:220`: `list_first` moves one row in every frame that has a wheel event, whatever its size or unit, while the drum kit's pad grid (kitview.rs 162) converts points to notches and adds up the fractions. Example: In a rack with 30 chains, a short two-finger swipe sends about 20 small point-sized wheel events over as many frames. The list jumps about 20 rows instead of one or two.

**Fix:** Add up the movement by unit in `list_first` too, and move a row per whole notch.

### - [x] 1646. Screen readers can't tell the Drum Synth's pads apart: all twelve are named "Pad" (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Every control drawn by hand that had one name for several was looked for and given what it shows: the Drum Synth's and a kit's pads and their buttons, chains, effects, a rack's chains, macros, variations and devices, the clip panel's sections and tabs, the lane tabs, Fold, scenes, track headers, locators and time signatures.
- **To verify:** `app::panel_tests::controls_are_called_what_they_show`; with a screen reader: docs/TRY-OUTS.md

`src/devview.rs:713`: The same fixed names are given to the kit's pads and chains (kitview.rs 194 and 358), the rack's chains, macros and variations (rackview.rs 164, 369 and 414) and the clip editor's three tabs (clippanel.rs 1277). Example: With a screen reader on, move over the Drum Synth's display or the clip editor's bar. It says "Pad" twelve times, or "Tab" three times, and never Kick, Snare, Notes or Envelopes.

**Fix:** Pass each target's own shown name, as was done for the Chorus's mode buttons.

### - [x] 1647. Several controls that do nothing in the present mode are still drawn as active, with no reason in the Info View (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `device_modes::idle` has the rules for Compressor, Stereo Utility, MIDI Echo, Length, Scale and Velocity.
- **To verify:** `device_modes::tests::the_rules_name_real_controls` (each rule both ways)

`src/device_modes.rs:13`: `idle` has no rule for the Stereo Utility's Bass Freq (Bass Mono off), the MIDI echo's Time and Time (ms) (Sync), the MIDI length's Length and Sync Length (Sync), the MIDI scale's Root and Scale (Own Scale off) or the MIDI velocity's Fixed (other modes). Example: Add a Note Length device with Sync off and turn Sync Length. Nothing changes and the knob isn't dimmed, whereas the same kind of control on the Tempo Echo is dimmed and explained.

**Fix:** Add a rule for each.

### - [x] 1648. The dynamics display draws a curve the device doesn't follow in two cases (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `devview::dynamics_out`: Expand, Limit and the gate's Range as the devices have them; the Limiter's gain and the De-Esser's range were drawn wrong too and are fixed with it.
- **To verify:** `app::panel_tests::a_dynamics_curve_is_what_the_device_does` (nine settings, each at five levels through the real device)

`src/devview.rs:386`: It never reads the compressor's Expand switch, which turns quiet parts down instead of loud ones, nor the gate's Range, which limits how far it turns down. Example: Set the Expander/Gate's Range to 6 dB: the curve still drops to the bottom below Threshold, although the sound falls by 6 dB at most. Switch on the Compressor's Expand: the curve still bends down above Threshold.

**Fix:** Draw the downward curve when Expand is on, and stop the gate's curve at Range below the input.

### - [x] 1649. The Tempo Echo's display puts Ping Pong repeats at the wrong times when the two sides differ (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `devview::echo_taps`: each side by its own time, Ping Pong from side to side.
- **To verify:** `app::panel_tests::the_echos_repeats_are_drawn_where_they_are_heard` (against the real device)

`src/devview.rs:498`: It places every right repeat at a multiple of twice the left time and never uses the right time, but the device feeds left into right, so the repeats come at L, L+R, 2L+R and so on. Example: With Link off, Ping Pong on, Time L 1/8 and Time R 1/4, the first right repeat is heard after three eighths. The display draws it at two eighths.

**Fix:** Step the taps by the left and right times in turn.

### - [x] 1650. The shortcuts shown for the three clip editors don't do what their menu entries do (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 21:03 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The commands open the Clip View on their editor; the menu's rows run the commands.
- **To verify:** `app::panel_tests::the_editors_commands_open_the_clip_view`

`src/menus.rs:744`: The View entries set the tab and open the Clip View, but Shift+Alt+1 to 3 only set `clip_tab` (command_run.rs 248-250). Example: With the Device View showing or the bottom panel hidden, press Shift+Alt+2, the shortcut shown beside Envelope Editor. Nothing visible happens, while the menu entry opens the clip's envelopes.

**Fix:** Have the commands open the Clip View too, and let the menu run the same commands.

### - [x] 1693. In the console, a log message with line breaks can overlap the rows around it, or make the list jump while scrolling (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `console::push` makes a row of each line.
- **To verify:** `console::tests::the_console_keeps_the_newest_lines_and_finds_them`

`src/console.rs:269`: `show_rows` counts every record as one line high, but a record with several lines is stored as one row and drawn taller. Example: A record holding a message of ten lines, such as a script error with its traceback, is logged. The console reserves one row for it but draws ten, so the scroll length is wrong and the list shifts as that record scrolls in and out of view.

**Fix:** Split a record into single lines in `push`, or draw only its first line and show the rest on hover.

### - [x] 1702. The grain instruments can show grains playing outside the chosen part of the sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:42 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The grains shown go round the region as the sound does.
- **To verify:** `grain::tests::the_grains_shown_stay_in_the_region`

`src/grain.rs:1357`: The sound wraps a grain that runs past Sample End back to Sample Start, but the display wraps its place by the whole file. Example: Grain Player with Sample Start 10 %, Sample End 12 % and long grains: the dots run on past 12 % on the waveform, over sound that is never played.

**Fix:** Wrap the shown place within the region, as the sound does.

### - [x] 1713. Capture MIDI loses a note when the same pitch is held on two channels or two keyboards (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Capture MIDI pairs notes by their own ids, as recording does.
- **To verify:** `app::panel_tests::a_captured_pitch_on_two_channels_is_two_notes`

`src/app.rs:2695`: `capture_midi` keeps open notes by pitch alone, so the second note-on replaces the first. #676 put this right for normal recording. Example: On an MPE keyboard, or two keyboards, press C3 on one channel, press C3 on another while the first is held, let both go, then use Capture MIDI. One of the two notes is missing and the other has the wrong length.

**Fix:** Keep the live note's id in the capture buffer and pair by it.

### - [x] 1714. A plug-in added inside a rack chain or a kit doesn't open its own window, though one added on the track does (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The queue looks for the device at any depth.
- **To verify:** `app::panel_tests::a_plug_in_in_a_rack_opens_its_window`

`src/app.rs:9654`: The queue that opens new plug-ins' windows looks only through the track's top-level devices. Example: Drop a hosted plug-in into a chain of an Instrument Rack. Its id is queued, no top-level device has that id, and the window never opens.

**Fix:** Look the device up with `song.find_device(uid)`.

### - [x] 1717. Hot-Swap stops working when tracks are moved, added or deleted while it is on, and the next device goes to the wrong place (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Hot-Swap keeps the device's id and finds its track when swapping. Deleting a track ended it whatever track it was on: now only with the device's own.
- **To verify:** `app::panel_tests::hot_swap_follows_its_device`

`src/app.rs:4093`: `hot_swap` keeps the track as a `TrackRef` index, which then names another track. Example: Turn Hot-Swap on for a device on track 3, delete track 1, then double-click a preset in the browser. The device isn't found on what is now track 3, so Hot-Swap ends silently and the preset is added to the selected track.

**Fix:** Keep the track's uid and find its index when swapping.

### - [x] 1718. A right-click in the velocity or chance lane changes the notes under it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The lane takes the main button only (velocity and chance).
- **To verify:** `app::panel_tests::a_right_click_sets_no_velocity`

`src/detail.rs:2923`: `is_pointer_button_down_on()` is true for any mouse button, as the comment at the piano keys (2314) notes, and this lane doesn't check for the main one. Example: Right-click in the lane within 5 pixels of a note's start, expecting a menu. The note's velocity or chance jumps to the pointer's height, and an Undo step is added.

**Fix:** Also require `i.pointer.primary_down()`.

### - [x] 1719. Painting across an existing note in Draw Mode puts a second note of the same pitch on top of it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `note_in_step`: no note is drawn where one of its pitch sounds in that step - pressed there, painted across, or the one in hand moved to its row.
- **To verify:** `app::panel_tests::drawing_over_a_note_doubles_nothing`

`src/detail.rs:2666`: The stroke checks only the steps it has drawn itself (`cols`), not the notes already in the clip. Example: A clip has a C3 at beat 2. Turn Draw Mode on, press on C3 at beat 1 and drag to beat 4. Two C3 notes now lie on beat 2; they play doubled, and deleting the visible one leaves the other.

**Fix:** Skip a step where a note of that pitch already lies.

### - [x] 1720. Insert Scene from the keyboard or the Create menu puts the new scene at the end although a scene is picked (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Insert Scene puts it after the picked scene.
- **To verify:** `app::panel_tests::insert_scene_goes_after_the_picked_one`

`src/app.rs:3073`: `insert_scene` looks only at a selected clip slot, and picking a scene clears that. The scene's own right-click menu inserts right after it. Example: In a Set with 20 scenes, click scene 3 and press the Insert Scene key. The new scene becomes number 21. Insert Scene in scene 3's right-click menu makes it number 4.

**Fix:** Use `picked_scene()` when no slot is selected.

### - [x] 1721. A MIDI effect that was grouped into a rack can't be moved left past another MIDI effect any more (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. `Device::role` counts a rack of MIDI effects alone as one: moving, placing, dropping on an audio track and Hot-Swap's section go by it. A Set saved with one behind its instrument still lets its devices be moved.
- **To verify:** `app::panel_tests::a_midi_rack_stays_before_the_instrument`

`src/detail.rs:3332`: `can_move` goes by `chain_rank`, which counts a rack holding only MIDI effects as an audio effect, while the engine runs it as a MIDI effect (`midi_only_rack`). Example: A track has Arpeggiator, Chord, Synth. Choose Group on Chord, then try to drag the new rack before the Arpeggiator. Move Left is greyed, and the drag says that MIDI effects come before the instrument and audio effects after it. The rack can be moved right past the synth, but not back.

**Fix:** Give a rack whose chains hold only MIDI effects the MIDI effect's rank.

### - [x] 1722. On the Main track's automation lane the chooser lists Pan under "Devices" (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. Main's tempo counts among the Mixer's entries.
- **To verify:** `app::panel_tests::mains_pan_is_in_the_mixers_list`

`src/arrange.rs:2361`: `n_mix` is `2 + sends_n`, but Main has a third mixer entry, Song Tempo, put in at the front (2325). Example: Show the Main track's automation lane and click its chooser. "Mixer" shows only Song Tempo and Volume, and Pan comes under the "Devices" heading, even with no device on Main.

**Fix:** Count the entries before the devices' ones are added, or add 1 for Main.

### - [x] 1723. Both crossfade assign buttons of a mixer strip are named "Crossfade B" to screen readers and anything else that reads control names (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. They are called Crossfade A and Crossfade B.
- **To verify:** `app::panel_tests::the_crossfade_buttons_say_their_side`

`src/session.rs:2471`: The name is picked with `k == 0`, but `k` is 1 for A and 2 for B. Example: Turn on View > Mixer Controls > Crossfader and go through a strip with a screen reader. The A button and the B button are both announced as "Crossfade B".

**Fix:** Compare with `k == 1`.

### - [x] 1724. A picked track's name plate in the Arrangement stays light blue in every theme (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. The Arrangement's plate takes the theme's selection colour, as the Session View's.
- **To verify:** `app::panel_tests::a_picked_header_has_the_themes_colour` (every theme)

`src/arrange.rs:2639`: `arr_header` uses the fixed colour, while the Session View's header (src/session.rs:827) and the Arrangement's own `arr_sel_col` take the theme's selection colour. Example: Choose a theme with its own selection colour and click a track's name in the Arrangement. The name plate turns light blue. In the Session View the same picked track shows the theme's colour, as does the time selection beside it.

**Fix:** Use `arr_sel_col()` here.

### - [x] 1725. After dragging a clip's edge, Paste can go to a different track from the clip just worked on (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:49 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 03:32 UTC. A drag on an edge or a fade picks the clip's track.
- **To verify:** `app::panel_tests::an_edge_drag_picks_the_clips_track` (edge and fade)

`src/arrange.rs:856`: The edge drag selects the clip but not its track, unlike a click on the clip. Example: Copy a clip with track 1 selected, drag the right edge of a clip on track 4, then press Ctrl+V. The clip on track 4 is highlighted, but the paste lands on track 1.

**Fix:** Also call `sel.set_track(TrackRef::Track(ti))` there.

### - [ ] 1731. Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise) (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/arrange.rs:402`: Alt pressed while a trackpad scroll coasts now stops the scroll dead, and Shift turns it sideways: the wheel events keep the modifiers the scroll began with, but the Arrangement also reads the live Alt and Shift keys. docs/TRY-OUTS.md CL 3 promises that it goes on scrolling and does not change direction, so that try-out will fail for two of its three keys (Ctrl is right). The piano roll (src/detail.rs), widgets::sideways and grainview read the live Shift the same way (by reading). Example: Harness probe: trackpad scroll, then ten Momentum events of 10 points each. No key: y 340 to 440. Ctrl: the same, no zoom. Alt: y stays 340 and no height changes. Shift: y stays 340, x 20 to 25.6. By reading, before the update Alt changed the track's height here and Shift already turned it sideways.

**Fix:** Take Alt and Shift from the wheel events' own modifiers, as CraftLibs' changelog says, or correct the CL 3 row.
