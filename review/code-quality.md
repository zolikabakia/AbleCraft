# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

### - [x] 1195. Two doc comments from the latest fixes sit on the wrong item. single.rs:524-526 describes read_handover (line 533, now without a doc) but sits on the test-only static READ_BEGAN added for #1035; transform.rs:638-639 describes generators_stop_at_their_limits (line 664, now without a doc) but sits on chop_and_ornament_stop_at_the_limit added for #1040 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. Both comments moved to their functions.
- **To verify:** Reading: each comment sits right above the item it describes (comments only, so no test can show it); the build, clippy and every test pass.

`src/single.rs:524`: Example: A reader takes the hand-over rules for a test static's description, and read_handover and the generators test have no description; 5 comment lines.

**Fix:** Move each older paragraph back above its own function.

### - [x] 1196. with_includes repeats parse's #define reading, its limits and its longest-name-first order (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 14:30 UTC. Both readers use the one `Defines` helper.
- **To verify:** `sfz::tests::a_name_defined_again_changes_from_there_on`

`src/sfz.rs:371`: The split into name and value, the 256-define and 4096-byte limits and the sort at sfz.rs:371-379 are the same as in parse at sfz.rs:163-173 and 182. Example: A fix to how #defines are read must be made twice: #1087 (a name defined again keeps its first value) fixed only in parse would leave #include names using the old value; about 8 lines.

**Fix:** One helper that adds a #define line to a Vec<(String, String)> in longest-first order, used by both (keep parse's own size check on the replacing).

### - [x] 1197. The Script window copies the Console's pop-out window shell and its Pop Out/Dock and close buttons. script_window (scripteditor.rs:142-158) matches console_window (console.rs:181-197) except for id, title, sizes and the contents called; the right-hand button block (scripteditor.rs:179-187) matches the one in console_contents apart from its hint texts (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 14:04 UTC. The two windows share their pop-out shell and their Dock / Pop Out / close buttons (`console::popped_out`, `console::dock_buttons`).
- **To verify:** `scripteditor::tests::the_window_runs_the_script_and_marks_its_error` (the window still draws and runs); reading

`src/scripteditor.rs:142`: Example: A fix to popped-out windows (closing, focus, keys) made in one misses the other; about 20 lines.

**Fix:** One helper that shows a popped-out tool window and returns whether it was closed, and one that draws the two buttons, used by both.

### - [x] 1198. The Script window's two test modules each define app_with_set and output. scripteditor.rs:417-430 repeats scriptview.rs:578-588 and 607-609; output is identical and app_with_set differs only in having one MIDI track instead of two (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 14:04 UTC. The editor's tests use `scriptview::tests::app_with_set` and `output`.
- **To verify:** reading; the tests pass

`src/scripteditor.rs:417`: Example: A change to how a test Set is prepared is made in one copy only; about 14 lines.

**Fix:** Make scriptview's test module and its two helpers pub(crate), and use them from scripteditor's tests (they do not depend on the track count).

### - [x] 1199. The held-Nudge test writes out the 'another thread holds the engine's lock' code that frame_while_locked in the same module already has. dialogs.rs:1363-1371 repeats dialogs.rs:1305-1313 line for line, and both end with the same release and join (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. One helper, `while_locked`, holds the engine's lock for both tests.
- **To verify:** `dialogs::lock_free_tests::a_held_nudge_waits_for_no_lock`, `dialogs::lock_free_tests::settings_and_the_control_bar_wait_for_no_lock`

`src/dialogs.rs:1364`: Example: A change to the lock-holding time or hand-shake in one copy leaves the other test measuring something else; about 10 lines.

**Fix:** A small helper that runs a closure while another thread holds the lock and returns how long it took, used by both.

### - [x] 1200. The first two install.sh tests build the same fake download folder and run the script with the same Command set-up. desktop.rs:345-357 repeats desktop.rs:301-316 (folders, install.sh, the two desktop files, the icon, the program and its mode), and both run closures set the same HOME, XDG and stdin options and the same success check (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. `download`, `run_script` and `install` are shared by the install.sh tests, the source install's too.
- **To verify:** `install_script_tests` (Linux)

`src/desktop.rs:345`: Example: A new file that install.sh needs must be added to each copy or one of these Linux-only tests fails on CI; about 25 lines.

**Fix:** One helper that makes the download folder and one that runs the script with given arguments and home, used by both tests.

### - [x] 1201. Eight stranded doc paragraphs in the engine and sound code sit on the wrong item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. All eight moved.
- **To verify:** Reading: each comment sits right above the item it describes (comments only, so no test can show it); the build, clippy and every test pass.

`src/engine.rs:606`: Move: engine.rs:606-610 to deliver_notes (633); 2443-2444 to apply_device_auto (2777); 5189 to emit_notes (5208) and 5190-5191 to chance_roll (5197), both now on range_vel; 5316-5319 to expression_msgs (5349); 5530-5532 to send_midi_out (5536); dsp_common.rs:77 to struct Ring (94); fx.rs:938-939 to EXT_FX_INFO (947). Example: range_vel, ext_input, ExprMsgs and others open with another item's description, while the functions described have none; about 18 comment lines.

**Fix:** Move each paragraph above the named item, which has no doc now.

### - [x] 1202. Four doc paragraphs are left over from older code and describe nothing that follows. engine.rs:1882-1884 (a rack switched off lets go) sits on chain_note_offs, though let_go (1960) has its own doc saying this; engine.rs:5561-5562 describes chain_rt keeping `old` devices, which its next paragraph replaced with `pool`; app.rs:716-717 is an older version of the bottom_hidden_info text right below it; controlbar.rs:1224 says bbs_text draws a field, but it only returns text and the drawing is bbs_field (145), which has its own doc (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. All four deleted.
- **To verify:** Reading: each comment sits right above the item it describes (comments only, so no test can show it); the build, clippy and every test pass.

`src/engine.rs:1882`: Example: The comments contradict the code they sit on; 8 comment lines.

**Fix:** Delete these paragraphs and keep the ones after them.

### - [x] 1203. About 20 stranded doc paragraphs in the interface, file, model and MCP code sit on the wrong item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. All moved, and one more found on the way (`browser::fav_key`'s, on `row_key`).
- **To verify:** Reading: each comment sits right above the item it describes (comments only, so no test can show it); the build, clippy and every test pass.

`src/app.rs:4418`: Move: app.rs:4418-4422 to fresh_set_view (4431), 4460 to load_demo (4470), 5718-5719 to pick_track_header (5743), 6377-6380 to handle_midi (6749); actions.rs:266 to save_default_set (297); browser.rs:336-337 to disclosure (349), 2380 to row_passes (2398); detail.rs:1488-1491 to audio_editor (1509), 1610 to piano_roll (1635), 3256-3259 to device_menu (3284); widgets.rs:664 to toggle_box (685); library.rs:26 to ensure_user_library (40), 110-115 to load_rack_preset (119), 283-284 to locate_sample (321); model.rs:2243-2244 to clip_end (2256), 5362 to song_tuning (5400), 5363 to song_tuning_table (5377); netsync.rs:137 to wrap (176); mcp.rs:160-161 to parse_notes (188); mcp_live.rs:341 to serve (347), 503-504 to answer_wait (512), 800 to tool_error (816), 921-923 to mcp_logic (969). Example: Main entry points such as handle_midi, mcp_logic, piano_roll and clip_end have no description, and their text misdescribes another function; about 45 comment lines.

**Fix:** Move each paragraph above the named item, which has no doc now.

### - [x] 1204. Eleven stranded doc paragraphs sit on the wrong test item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 duplicate and filler check)
- **Fixed:** 2026-12-30 15:43 UTC. All eleven moved.
- **To verify:** Reading: each comment sits right above the item it describes (comments only, so no test can show it); the build, clippy and every test pass.

`src/grain.rs:1335`: Move: grain.rs:1335-1336 to granular_takes_the_pedal_and_the_panic_messages (1428), 1352-1353 to a_stolen_voice_drops_its_old_grains (1383), 1700 to hold_keeps_the_chord_until_the_next (1740); cycleblend.rs:878 to cycle_blend_takes_bend_pedal_and_panic (895); inst/duo.rs:555-557 to the_pedal_and_lost_note_offs_spare_other_notes (578); arrange.rs:3304-3306 to mod clip_drag_view_tests (3337); detail.rs:3587-3588 to mod envelope_drag_tests (3613); dialogs.rs:1256-1259 to mod lock_free_tests (1296); plugins.rs:892-894 to a_plug_in_that_hung_a_scan_is_left_out_next_time (899), 1203-1204 to a_folder_change_is_not_undone_by_the_saved_folders (1228); stress.rs:484-485 to torture_edit (499). Example: The issue numbers in these comments point at the wrong test, so a validator looking for the test that proves a fix is misled; about 25 comment lines.

**Fix:** Move each paragraph above the named item, which has no doc now.
