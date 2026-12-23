# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(81).md`](../ISSUES(81).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 876. Effect test helpers copied between test modules (Low)
- **Status:** Validation 2026-12-23: the shared `test_util` helpers match the old copies, but an identical `crossings` copy is left at src/drumsamp.rs:351; switch it to `dsp_common::test_util::crossings`.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:13 UTC. A test-only `dsp_common::test_util` holds `run_at(p, sr, input)` (blocks of 512), `run_once(p, input)` (one block at 48 kHz), `sine` and `crossings`. fx4's `tests` and `timing_tests` use `run_at` and `sine` (their copies gone); fx3's and fx5's `run` are `run_once`; duo's and cycleblend's `crossings` are the shared one. Tests only (the seven fx4 test modules left as separate modules).
- **To verify:** the same test count passes (1042, as before), with clippy.
- **Fixed:** 2026-12-23 19:31 UTC. The last copy, drumsamp's test `crossings`, uses `dsp_common::test_util::crossings` too (src/drumsamp.rs), as the validation asked. Tests only.
- **To verify:** The same test count passes (1,106), with clippy; no `fn crossings` left outside dsp_common::test_util.

`src/fx4.rs:2139`: In fx4, `timing_tests::run(p, sr, input)` (2139) is `tests::run(p, input)` (1810) with a rate argument, and `sine` is identical at 1806 and 2150; `fx3::tests::run` (src/fx3.rs:865) equals `fx5::tests::run` (src/fx5.rs:571); `crossings` is identical at src/inst/duo.rs:515 and src/cycleblend.rs:999. fx4 has seven separate test modules.

**Fix:** One `run(p, sr, input)` and one `sine` in fx4's `mod tests`, used by the other fx4 test modules (optionally merged); one shared `run` and `crossings` for fx3/fx5/duo/cycleblend (e.g. a cfg(test) module in dsp_common). Check: the same test count passes.

### - [x] 882. Delay Compensation key is unpacked into pdc_compute three times (Low)
- **Status:** Validation 2026-12-23: the refactor is pure, but `pdc_for_key` went in between `pdc_compute`'s doc comment and `pdc_compute` (src/engine.rs:1148-1164): the 'Works out the waits...' paragraph now sits on `pdc_for_key` and `pdc_compute` has no doc. Move it back above `pdc_compute`.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:32 UTC. As the Fix line: `pdc_for_key(song, bp, key)` next to `pdc_compute` unpacks the key, works out the Delay Compensation and gives it the key; `plan_for`, `serve_pdc` and the offline branch use it (the same allocations as before: the key is cloned where it was) (src/engine.rs). Pure cleanup.
- **To verify:** the delay compensation tests and `a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread` pass unchanged, with clippy and the full suite.
- **Fixed:** 2026-12-23 19:33 UTC. The 'Works out the waits...' paragraph is back on `pdc_compute`, where it belongs; `pdc_for_key` keeps only its own (src/engine.rs), as the validation asked. Comment only.
- **To verify:** The diff moves six /// lines; build, clippy and the full suite pass.

`src/engine.rs:3091`: The same slice-the-key, pdc_compute, set p.key lines at src/engine.rs:3090-3092 (plan_for), 3113-3115 (serve_pdc) and 3737-3739 (offline branch); the key layout is repeated at every site. None is real-time.

**Fix:** `fn pdc_for_key(song, bp, key) -> Pdc` next to pdc_key_into, used by all three (no new allocation). Check: the delay compensation tests and a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread.

### - [x] 893. Crate-wide allow(dead_code) hides 12 functions nothing calls (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:09 UTC. The twelve are deleted: `widgets::setup_style`, `KNOB`, `SLOT`, `stop_square`, `menus::MENU_TXT`, `controlbar::pos_digits`, `App::held_keys_empty`, `song_scale_label`, `preview_sample`, `commit_groove`, `pr_zoom_at` and `settle_pending` (its doc's point added to `settle_pending_as`'s). Fixed in part: the crate-wide `allow(dead_code)` stays for now - turning it off needs `cargo check` on Linux and macOS to find their cfg-only items, which this Windows run can't do, and a guess would turn CI red.
- **To verify:** the build, clippy and the full suite pass; for the rest, a run that can check Linux and macOS drops the lint and lists what is left.
- **Note:** 2026-12-23 19:34 UTC (Fix run 9). The rest not done this run, as before: with `dead_code` dropped from main.rs's allow, clippy on Windows (-D warnings) reports 34 items - app.rs fields delay_comp, solo_in_place, launch_q_on, spec_cache and App::track_uid; arrange::grid_name; browser::SIDE_W; controlbar::DARK; devview::unused; fx::kit_pad_mix; help::Section (its title) and MANUAL; craftfx::KINDS (now read only by its test); fx3::LS; icons::SETTINGS; inst MalVoice::ph; engine from_frames/is_empty (1331), is_empty (1439), open_editor, sync_song; model plays (1427); plugins::missing; session::MIXER_H; glkeep EGL, GLX, CGL, KEEPS_CONTEXT, had_context, KEEPS; missing::tracks_to_freeze; demo::arrangement_seconds; surface::VPOT_PUSH; transform Semi; widgets::knob; single own_intake, sender_into. Several are per-platform (glkeep's, single's intake helpers) or used by tests only; CI lints Linux and both Macs with -D warnings, so turning the lint on needs those platforms checked in the same run (a cfg_attr or cfg(test) per item). Left as it was: the crate-wide allow stays.
- **Fixed:** 2026-12-23 20:52 UTC. 2026-12-23 00:09 UTC: the twelve are deleted (widgets::setup_style, KNOB, SLOT, stop_square, menus::MENU_TXT, controlbar::pos_digits, App::held_keys_empty, song_scale_label, preview_sample, commit_groove, pr_zoom_at, settle_pending). 2026-12-23 21:10 UTC, the rest: the crate-wide allow(dead_code) is gone (main.rs allows only deprecated). Deleted as nothing uses them: App::track_uid and the fields delay_comp, solo_in_place, launch_q_on, spec_cache; arrange::grid_name; browser::SIDE_W; controlbar::DARK; devview::unused; the take's is_empty; fx3::LS; help's Section and MANUAL (a copy of the manual no screen showed; its test line with it); MalVoice::ph; Zone::plays; plugins::missing; session::MIXER_H; surface::VPOT_PUSH; transform's Fmt::Semi; widgets::knob; icons::SETTINGS. For tests only (#[cfg(test)]): craftfx::KINDS, demo::arrangement_seconds, InputRing::from_frames and is_empty, Engine::open_editor, engine::sync_song, fx::kit_pad_mix, missing::tracks_to_freeze, GlKeep::had_context, KEEPS_CONTEXT and each sys::KEEPS. Each system's own, allowed where unused: glkeep's WGL (Windows), EGL and GLX (Linux), CGL (macOS), single::own_intake (macOS) and sender_into, plugkeys::is_ablecraft_window (Windows)
- **To verify:** clippy -D warnings passes on Windows (done) and cargo check on Linux (WSL Fedora) shows no warning (done 2026-12-23); the CI's clippy on Linux and both macOS jobs passes; the full suite passes

`src/main.rs:6`: Only definitions found for widgets::setup_style (src/widgets.rs:283-317), widgets::KNOB (193), widgets::SLOT (147), widgets::stop_square (767), menus::MENU_TXT (src/menus.rs:9), controlbar::pos_digits (src/controlbar.rs:1246-1254), App::held_keys_empty (src/app.rs:2317), App::song_scale_label (2466), App::preview_sample (3858), App::commit_groove (5417-5425), App::pr_zoom_at (src/detail.rs:1595) and App::settle_pending (src/app.rs:1797; callers use settle_pending_as).

**Fix:** Delete them (move settle_pending's doc onto settle_pending_as). Drop dead_code from the allow at main.rs:6 locally and run cargo check --all-targets on Windows and Linux to list the rest; delete those too, giving cfg-only items their cfg_attr; then keep the lint on. Check: clippy -D warnings and the tests.

### - [x] 895. The same drag-to-change, double-click-to-reset field logic is written 10 times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 20:25 UTC. 2026-12-23: one widgets::drag_or_reset(resp, v, drag, range, reset) -> Option<f32>; the arrangement's volume, pan and send fields, the session strip's delay, volume and split pan, the rack chain's volume and pan, the kit send and the Drum Bus arrow and value box use it, each keeping its own steps, look, id and hint
- **To verify:** widgets::drag_or_reset_tests::a_field_drags_within_its_range_and_a_double_click_resets_it, and the rackview, kitview and session strip tests, pass; dragging and double-clicking these fields in the app behaves as before

`src/arrange.rs:3014`: arrange vol_bar/pan_bar/send_bar (src/arrange.rs:3014-3024, 3078-3088, 3108-3118); session track delay, volume, split pan (src/session.rs:1426-1438, 1616-1628, 1631-1653); rackview chain volume/pan (src/rackview.rs:184-198, 201-214); kitview send (src/kitview.rs:546-558); drumbusview arrow and value box (src/drumbusview.rs:102-111, 131-145). Only factors, range and reset differ.

**Fix:** One pure `widgets::drag_or_reset(resp, v, per_pt, range, reset) -> Option<f32>`; each caller keeps its interact, painting, ids and hint (look and screen-reader tree unchanged). Add a unit test via testui::Harness. Check: the rackview, kitview and session strip tests.

### - [ ] 896. Drag pixels to whole steps with a stored remainder is written 4 times (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Note:** 2026-12-23 00:20 UTC (Fix run 7). Skipped as not a pure cleanup: the clip panel's drag fields and the envelope length keep a drag's leftover pixels for the next drag, and the shared helper would clear them when a drag stops, as the control bar does - a change in how those fields respond. For the person to decide, or a fix run that may change behaviour.

`src/controlbar.rs:56`: controlbar drag_steps (src/controlbar.rs:62-72, cleared on drag stop), clippanel drag_field (src/clippanel.rs:72-79, never cleared), clippanel pitch box (830-845), detail envelope length (src/detail.rs:1224-1233, never cleared).

**Fix:** One `widgets::drag_step_count(ui, resp, key, dy, px) -> i32` that clears on drag stop, used by all four (the two that never cleared now match the control bar's documented behaviour). Test: drag 2.5 steps, let go, drag 0.6: 2 then 0. Check: the control bar target test.

### - [x] 897. The chooser chevron is drawn by the same polyline in 5 places (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 19:37 UTC. One `widgets::chevron(painter, c, col, width)` draws the chooser chevron; the control bar's `chooser_arrow`, the two in the clip panel, the session one and the detail one (keeping its 1.3 width) call it - the same polyline, so the look is unchanged.
- **To verify:** Build, clippy and the full suite pass; the shape is the same points and widths as before (--screenshot captures unchanged).

`src/controlbar.rs:102`: src/controlbar.rs:103 (chooser_arrow, used 6 times), src/clippanel.rs:100 and 1262, src/session.rs:2014, src/detail.rs:1138 (width 1.3; others 1.4).

**Fix:** Move it to `widgets::chevron(painter, c, col, width)` and use it everywhere (detail keeps 1.3). Check: --screenshot captures unchanged.

### - [x] 901. Workflow repeats the build-error step 3 times and the apt list twice, with dead matrix.arch terms (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 20:20 UTC. 2026-12-23: the build-error step is one script (tools/show-build-errors.sh, each system passing its own error words), the apt list one script (tools/install-linux-deps.sh), and the dead matrix.arch terms are gone from the Linux and Windows concurrency groups
- **To verify:** the same job names and concurrency groups on the next run, all four platforms green; a failed build still shows its Errors and End of the log annotations
- **Fixed:** 2026-12-23 20:55 UTC. 2026-12-23: the build-error step is one script (tools/show-build-errors.sh, each system passing its own error words), the apt list one script (tools/install-linux-deps.sh), and the dead matrix.arch terms are gone from the Linux and Windows concurrency groups. 2026-12-23 21:20 UTC: the macOS and Linux run lines are quoted - unquoted, their 'ld: ...' words made GitHub refuse the whole workflow (every push from a8ab4a5b to 3fa63aae built nothing); new test packaging_tests::no_plain_workflow_value_holds_a_colon_and_space fails on that file
- **To verify:** the test above passes; the next Build run starts its jobs with the same names and groups and is green on all four platforms; a failed build still shows its Errors and End of the log annotations

`.github/workflows/build.yml:47`: 'Show the build errors' at build.yml:47-53, 94-100, 140-147 differs only in grep words; the apt-get list is at 78-83 and 176-182; the linux and windows concurrency groups (64, 114) contain a matrix.arch term that is always empty.

**Fix:** tools/show-build-errors.sh (extra pattern as $1) and tools/install-linux-deps.sh called from the steps; drop the matrix.arch term. Check: same job names and groups, all four platforms green.

### - [x] 902. Two MCP check scripts repeat the same start-AbleCraft code (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 20:31 UTC. 2026-12-23: tools/ablecraft_home.py's started(run, prefix, port, level, confirm, rate) writes the config, starts AbleCraft in its own home, waits for its port and ends it and removes the home; mcp-check.py and mcp-batch-undo-check.py use it with today's values
- **To verify:** python tools/mcp-check-test.py prints PASS (it does); mcp-batch-undo-check.py passes against the release build (it does); mcp-check.py prints the same lines as before (the same as the old script on 2026-12-23, both ending FAIL on wait_for_change: since #826 a playback start by an assistant wakes no wait, which the check still expects - not this change)

`tools/mcp-batch-undo-check.py:7`: tools/mcp-check.py:7-27 and tools/mcp-batch-undo-check.py:7-35 write the same config, start the exe, poll the port and clean up the same way (59-66 and the matching finally).

**Fix:** tools/ablecraft_home.py with a `started(..)` context manager used by both with today's values. Check: python tools/mcp-check-test.py prints PASS; both scripts pass against the release build.

### - [x] 903. Forwarding-only wrappers and local aliases in widgets.rs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 19:40 UTC. One `widgets::fader` with the `rms` parameter (the plain callers pass None; `fader_levels` became it); `text_on` is gone, its callers use `theme::on_fill` as 21 places already did; the local `to_t`/`from_t` aliases are gone (src/widgets.rs and its callers). The look is unchanged.
- **To verify:** `a_fader_with_no_travel_stays_put`, `every_button_label_reads_in_every_theme` and the full suite pass, with clippy.

`src/widgets.rs:674`: widgets::fader (src/widgets.rs:674-676) only calls fader_levels(.., None) (callers session.rs:762 and a test); text_on (219-221) only returns theme::on_fill(bg) (27 callers, while 21 places call on_fill directly); `let to_t = meter_t; let from_t = meter_db;` (682-683) only rename.

**Fix:** One `fader` with the rms parameter; drop the aliases; replace text_on with theme::on_fill and delete it. Check: a_fader_with_no_travel_stays_put, every_button_label_reads_in_every_theme, full cargo test.

### - [x] 905. About 50 tests still build temp folders by hand instead of `TestDir` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))
- **Fixed:** 2026-12-23 20:36 UTC. 2026-12-23: the tests in app.rs (17 and temp_wavs), engine.rs (8 and the export temp helper), library.rs (6), mcp.rs (6), sfz.rs (3), plugins.rs (3) and codec_tests.rs (1) take their folder from crate::test_dir::TestDir; their own create and remove lines are gone, every assertion unchanged (App::for_tests' screenshot path and the drop test's never-made file stay as they are: no folder is made)
- **To verify:** the full suite passes (1109 on 2026-12-23) and a run leaves no ablecraft-* folder in the temp folder (none new on 2026-12-23)

`src/app.rs:8722, 9153, 9347, 9416, 9494, 9685, 10150; src/engine.rs:10138-10263, 12402; src/library.rs:192, 730, 781, 1802; src/mcp.rs:776-1045; src/sfz.rs:510, 531, 609; src/plugins.rs:1100-1142; src/codec_tests.rs:133`: #873 moved the tests it listed onto `crate::test_dir::TestDir`, but these still build `temp_dir().join(..process::id())` and remove it by hand (or not at all), the same pattern #873 removed: duplicate setup, and a failed assertion leaves the folder behind.

**Fix:** Use `TestDir` (bind it for the test's life, `let (_dir, p) = ...` where a path is needed). Tests only; every assertion unchanged; the full suite covers it.

### - [x] 940. Adding a scene at the end when a track has no empty slot is written three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 19:43 UTC. One `App::append_scene` (a scene added at the end, named by its number; its row) replaces the three copies in capture_midi, session_record and slot_for_drop (src/app.rs).
- **To verify:** `a_dropped_clip_keeps_a_filled_slot_and_the_row`, `capture_measures_a_note_held_across_play_or_stop`, `captured_clips_have_ids_of_their_own`, `stop_all_finishes_a_slot_recording` and the full suite pass.

`src/app.rs:2372, 2402, 3859`: capture_midi (2372-2378), session_record (2402-2408) and slot_for_drop (3859-3865) run the same arm: `None => { self.song.scenes.push(Scene::new(format!("{}", self.song.scenes.len() + 1))); self.song.fix(); self.song.scenes.len() - 1 }`. Other scene inserts differ (index, tempo, 'Captured', editops.rs:526) and stay.

**Fix:** `fn append_scene(&mut self) -> usize` on App; `None => self.append_scene()` at the three sites. Covered by a_dropped_clip_keeps_a_filled_slot_and_the_row, capture_measures_a_note_held_across_play_or_stop, captured_clips_have_ids_of_their_own, stop_all_finishes_a_slot_recording.

### - [x] 941. The clip panel's 'move to the next column' block is pasted five times with the same comment (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:16 UTC. A small `Cols` (each column's height, how many sections placed, the current column) with `next(&mut y)` - the comment once, as its doc - replaces the five pasted blocks; each site is `let c = cols.next(&mut y); (x, w, half, lx, rx) = place(c);`, and the end keeps the last column's height through `cols` (src/clippanel.rs). The same steps in the same order (`place` doesn't read y); the last section now counts itself too, read by nothing after it.
- **To verify:** The clip panel tests and the full suite pass; the --screenshot clip panel captures are pixel-identical to before.

`src/clippanel.rs:346, 697, 812, 1011, 1134`: Each section repeats `if shown { col_y[cur_c] = y; let c = sec_i % ncols; sec_i += 1; cur_c = c; (x, w, half, lx, rx) = place(c); y = col_y[c]; }` under the same comment; the last copy leaves out `sec_i += 1`, but sec_i is never read after it, so adding it changes nothing.

**Fix:** A small local `struct Cols { col_y, sec_i, cur }` with `fn next(&mut self, y: &mut f32) -> usize` (save y, move on, load the new column's y); each site `if shown { let c = cols.next(&mut y); (x, w, half, lx, rx) = place(c); }`; the comment once on `next`; 1173 becomes `cols.col_y[cols.cur] = y`. Covered by the clippanel tests and the --screenshot clip panel captures (must be pixel-identical).

### - [x] 942. Right-clicking a track header: the 'keep the picked tracks, or pick this one' block is written three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 19:48 UTC. One `App::pick_for_track_menu(tr)` (the Session's comment as its doc) replaces the three copies: the Arrangement header body, its grey height-drag area and the Session header (src/app.rs, src/arrange.rs, src/session.rs).
- **To verify:** `session::menu_delete_tests::a_right_click_on_a_picked_track_keeps_the_pick` (two tracks picked through the harness, a right-click on one keeps both, on another picks it alone) and the full suite pass.

`src/arrange.rs:2573, 2600; src/session.rs:953`: Arrangement header body, its grey height-drag area and the Session header each run `if resp.secondary_clicked() { let keep = matches!(tr, TrackRef::Track(ti) if self.selected_tracks().contains(&ti)); if !keep { self.sel.set_track(tr); self.sel_more.clear(); } }`.

**Fix:** `fn pick_for_track_menu(&mut self, tr: TrackRef)` on App (Session's comment as its doc), called at the three sites. Add a short Harness test: right-click one of two picked tracks, both stay picked.

### - [x] 943. A return's letter `(b'A' + i as u8 % 26) as char` is typed out at about a dozen sites; the track-number label match twice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 19:51 UTC. `model::return_letter(i)` (the same `(b'A' + i as u8 % 26) as char`) is used at the thirteen sites, and `model::track_number(tr)` for the two activator labels (arrange.rs, session.rs); session.rs's `(k % 26) as u8` send name is left as the finding says (it differs past 255). Labels and screen-reader names unchanged.
- **To verify:** `the_strips_solo_and_arm_are_named_and_answer_clicks`, the automation chooser tests and the full suite pass, with clippy.

`src/arrange.rs:2250, 2854, 2935; src/detail.rs:1167; src/session.rs:1499, 1540, 2198, 2348; src/app.rs:6978; src/model.rs:1022, 3401, 5221, 5358`: The same expression turns return index i into A..Z. The activator label match (Track -> i+1, Return -> letter, Master -> empty) is the same at arrange.rs:2854-2858 and session.rs:2348-2352. arrange.rs:2250 and detail.rs:1167 build 'Send X', which AutoTarget::Send(i).name() returns. Leave session.rs:1529 out: `(k % 26) as u8` on a usize differs for k >= 256.

**Fix:** `pub fn return_letter(i: usize) -> char` in model.rs used at every listed site (not session.rs:1529); `fn track_number(tr: TrackRef) -> String` for the two activator labels. Screen-reader labels unchanged: covered by the_strips_solo_and_arm_are_named_and_answer_clicks, the automation chooser tests, the screenshots.

### - [x] 945. Mixing a stereo pair into the Ext. Out sends is written three times in the engine (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 19:53 UTC. One `add_to_ext_pair(ext_send, pair, src, n)` beside `mix_out` (the pair held to those there are) adds the same samples in the same order for a track's Ext. Out, a return's and the External Audio Effect's send (src/engine.rs); no allocation, bit-identical.
- **To verify:** `the_external_effect_sends_out_and_returns_from_the_card`, the Ext. Out checks in return_and_main_tests, the golden tests and `a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread` pass, with the full suite.

`src/engine.rs:4098, 4624, 5889`: Track Ext. Out, return Ext. Out and the External Effect device each compute `pair = (x as usize).min(EXT_CH / 2 - 1)` and add `src[c][i]` into `ext_send[pair*2+c][i]`; only the source and where the pair comes from differ. A free function adds the same samples in the same order with no allocation: bit-identical.

**Fix:** `fn add_to_ext_pair(ext_send: &mut [Vec<f32>], pair: usize, src: &[Vec<f32>], n: usize)` (clamps the pair) beside mix_out, called at the three sites. Covered by the_external_effect_sends_out_and_returns_from_the_card, the Ext. Out checks in return_and_main_tests, the golden tests and a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread.

### - [x] 947. craftdlg::info rebuilds panel()'s frame and question_detail's muted-lines loop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:11 UTC. `craftdlg::info` is `panel` around its heading and lines (the same DialogFrame and Close footer), and one `show_lines` draws the muted/plain lines for it and `question_detail` (src/craftdlg.rs). Text, widths (460/440) and footer unchanged.
- **To verify:** The craft dialog tests in dialogs.rs and the full suite pass, with clippy.

`src/craftdlg.rs:120, 143, 75, 130`: info (120-139) is the same DialogFrame + Close footer that panel (143-151) builds, and its `for (text, muted) in lines` loop (130-137) copies question_detail's (75-82). Text, widths (460/440) and footer unchanged.

**Fix:** `fn show_lines(ui, lines: &[(&str, bool)])` used by question_detail and info; info becomes `panel(ui, title, close, |ui| { ui.set_max_width(460.0); Text::new(heading.to_owned()).show(ui); show_lines(ui, lines); })`. Covered by the craft dialog tests in dialogs.rs and the screenshots; the AccessKit tree is the same.

### - [x] 948. Double-click-to-default for device curve handles is written three times in devview (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 19:58 UTC. One `push_defaults(d, names, edits)` beside `pidx` puts curve-handle controls back to their defaults; the EQ band handle, the Auto Filter handle and the dynamics threshold call it in their double-click branches (src/devview.rs).
- **To verify:** `detail::tests::a_double_click_on_a_curve_handle_resets_it` (a harness double-click on the Compressor's threshold handle resets Threshold), `every_device_panel_draws_with_no_sound` and the full suite pass.

`src/devview.rs:265, 322, 417`: The EQ band handle, the Auto Filter handle and the dynamics threshold each run `if let Some(k) = pidx(d, name) && let Some(def) = d.info().map(|i| i.params[k].default) { edits.push((k, def)); }` over their names.

**Fix:** `fn push_defaults(d: &Device, names: &[&str], edits: &mut Vec<(usize, f32)>)` beside pidx/pval, called in the three double_clicked branches. Covered by every_device_panel_draws_with_no_sound; add a one-line Harness double-click check.

### - [x] 949. The root-note menu and the clip grid menu are each written twice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:14 UTC. `App::key_menu_items(ui, names)` and `App::grid_menu_items(ui)` hold the root-note and grid menu items, called inside the existing popups of the clip panel (NOTE_NAMES) and control bar (NOTE_NAMES_DUAL) and the two grid choosers; each site keeps its chooser, id and hint (src/clippanel.rs, src/controlbar.rs).
- **To verify:** `the_control_bars_targets_are_named_and_answer_clicks_and_drags`, the clip panel tests and the full suite pass, with clippy.

`src/clippanel.rs:583, 925, 1264; src/controlbar.rs:645`: The root-note popup body is the same in the clip panel (NOTE_NAMES) and the control bar (NOTE_NAMES_DUAL), only the name list differs. The grid popup `for (lab, g) in GRIDS {...}` is the same at clippanel.rs:925-931 and 1264-1270. The scale menus differ and stay.

**Fix:** `fn key_menu_items(&mut self, ui, names: &[&str])` and `fn grid_menu_items(&mut self, ui)` on App, called inside the existing Popup closures; each site keeps its own chooser, id and hint. Covered by the_control_bars_targets_are_named_and_answer_clicks_and_drags, the clip panel tests, the screenshots.

### - [x] 950. The piano roll's fold-to-scale and fold-to-clip-pitches row lists are worked out twice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:02 UTC. Two functions hold the fold rules, `clip_pitches` (fold to the clip's notes) and `scale_fold_pitches` (fold to the scale, 13 around the notes, 41..89 when empty); the clip-switch `pr_top` and `fold_rows`' 1/2 arms use them (the drum-map arm stays) (src/detail.rs).
- **To verify:** `folding_to_the_scale_copies_no_set`, `a_horizontal_zoom_only_changes_the_time_scale` and the full suite pass, with clippy.

`src/detail.rs:1027, 1680`: On a clip switch (1027-1039) pr_top is set from the count of fold rows, built by the same rules (mode 2: lowest..highest pitch ±13, default 41..89, filtered by ks.has; mode 1: sorted dedup pitches) as fold_rows (1680-1693, which also has a drum-map arm that stays).

**Fix:** `fn fold_pitches(clip: &Clip, mode: u8, ks: &KeyScale) -> Vec<u8>` (modes 1 and 2) used in fold_rows' 1/2 arms and at 1027-1039. Covered by folding_to_the_scale_copies_no_set and a_horizontal_zoom_only_changes_the_time_scale.

### - [x] 954. The 'folder beside the Set for rendered audio' block and the file-name cleaner are copied into every render command (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:09 UTC. One `App::render_dir(sub)` (beside `file_stamp`: Samples/<sub> beside the Set or <sub> in AbleCraft's folder, made if missing) and one `safe_file_name` replace the copies in Slice, Separate Stems, Consolidate, Freeze, Bounce and Record; Collect's name cleaner calls it with its `.trim()` (src/editops.rs, src/app.rs). Folders and file names byte-identical. The packaging test that finds the folders AbleCraft writes now also recognises `render_dir("...")` (src/main.rs).
- **To verify:** The slice, separate-stems, consolidate and freeze/bounce tests, `packaging_tests::uninstall_keeps_the_audio_sets_may_use` and the full suite pass.

`src/editops.rs:619-625, 729-735, 936-942; src/app.rs:5266-5271, 5378-5383, 6850-6856, 4796`: Slice (Sliced), Separate Stems (Separated), Consolidate (Consolidated), Freeze (Frozen), Bounce (Bounced) and Record (Recorded) each write `match &self.path { Some(p) => p.parent().map(|d| d.join("Samples").join(X)).unwrap_or_else(|| app_dir().join(X)), None => app_dir().join(X) }; let _ = create_dir_all(&dir);` and the same `safe` name map (alphanumeric, space, '-' kept, else '_'). Only the folder name differs; the stamps differ and stay. app.rs:4796 is the same cleaner plus `.trim()`.

**Fix:** `fn render_dir(&self, sub: &str) -> PathBuf` on App in editops.rs beside file_stamp (makes the folder, errors ignored as now) and a free `fn safe_file_name(s: &str) -> String`; the six sites call them; 4796 becomes `safe_file_name(s).trim().to_string()`. File names and folders byte-identical. Covered by the slice, separate-stems, consolidate and freeze/bounce tests.

### - [x] 959. Two leftover doc lines: an orphan 'Swing grooves' line on TUNINGS and a repeated summary line on count_lines (Low)
- **Status:** Validation 2026-12-23: the manual_pdf.rs half is clean, but the model.rs line was `GROOVES`' own doc (`pub const GROOVES` at src/model.rs:5174 still exists): put 'Swing grooves for the browser: (name, grid in beats, swing percent 50..75).' back above it.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:39 UTC. The orphan 'Swing grooves' line on `TUNINGS` (model.rs) and the older one-line summary on `count_lines` (manual_pdf.rs) are deleted. Comments only.
- **To verify:** The diff shows two deleted /// lines; build, clippy and the full suite pass.
- **Fixed:** 2026-12-23 19:00 UTC. The 'Swing grooves for the browser: (name, grid in beats, swing percent 50..75).' line, deleted in run 8 as an orphan on TUNINGS, is put back where it belongs: on `GROOVES` (src/model.rs), which does exist. Comment only.
- **To verify:** The diff adds one /// line above GROOVES; build, clippy and the full suite pass.

`src/model.rs:5049, src/manual_pdf.rs:348`: model.rs:5049 '/// Swing grooves for the browser...' opens TUNINGS' doc, though no swing-groove list exists any more. manual_pdf.rs:348 is an older one-line summary the next three lines restate in full.

**Fix:** Delete both lines. Comments only.

### - [x] 960. capture-popups.py and single-instance-check.py carry the same control-channel call() and start-up poll (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:32 UTC. 2026-12-23: tools/control_channel.py holds call(port, token, method, params, timeout) and wait_started(port, token, timeout) (the ok answer, else the last one or None); capture-popups.py (20 s) and single-instance-check.py (10 s, its FAIL text with the last answer) use them
- **To verify:** both scripts run against the release build print the same lines as before (done 2026-12-23: single-instance-check PASS, capture-popups with a cmd step saved 0.png and 1.png, outputs equal apart from the temporary folder name)

`tools/capture-popups.py:24-34, 50-58; tools/single-instance-check.py:25-35, 42-54`: Both define `call(method, params)` (connect to 127.0.0.1:port, `auth {token}` and the request, return the auth error or the second line) and poll `call("app.state")` 60 x 0.5 s. Differences: socket timeout 20 s vs 10 s; single-instance-check keeps the last answer for its FAIL text. (#902 is the separate MCP pair.)

**Fix:** tools/control_channel.py with `call(port, token, method, params=None, timeout=10)` and `wait_started(port, token)` returning the last answer or None; each script passes its own timeout and keeps its own FAIL message. Run both against the release build and compare output.

### - [x] 961. The first plug-in scan and Rescan start their thread with the same body (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 20:05 UTC. One `spawn_scan(st, what, scan, done)` starts the scan thread for both the first scan and Rescan: thread name 'plug-in {what}', the same log text, `done(v.len())` before the list is set (Rescan's count), the flag cleared at the end or on a failed start (src/plugins.rs).
- **To verify:** `the_first_scan_never_holds_up_the_window`, `a_rescan_never_holds_up_the_window` and the full suite pass.

`src/plugins.rs:572-583, 611-623`: list_in and rescan_in spawn a named thread running `catch_unwind(scan).unwrap_or_default()`, set st.list, clear st.scanning, and on spawn failure log and clear st.scanning. Differences: thread name and log text ('scan'/'rescan'), rescan stores RESCAN_DONE = v.len() before setting the list and returns a bool.

**Fix:** `fn spawn_scan(st, what: &str, scan, done: fn(usize)) -> bool` naming the thread 'plug-in {what}', logging 'couldn't start the plug-in {what}: {e}', calling done(v.len()) before setting the list. Same order and texts. Covered by the_first_scan_never_holds_up_the_window and a_rescan_never_holds_up_the_window. (Touches the code #912 changes: do #912 first.)

### - [x] 965. Seven more written-out xorshift32 copies in sound code beside `dsp_common::Rng` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 12:30 UTC, commit `364cf673` (Read-only check of fix run 8's cleanups)
- **Fixed:** 2026-12-23 19:06 UTC. The seven written-out xorshift32 loops in sound code use `crate::dsp_common::Rng` (now Clone, Copy, Default) with the same nonzero seeds and draw order: the MIDI effects' random (engine.rs), Erode's and Vinyl's noise (fx2.rs, `Rng` imported as `Noise`, -1..1 from `bi`), Granular's `rand`, the Mallet's click noise, the String Synth's pluck and the drum synths' noise (inst.rs), the Duo Synth's `rnd` (inst/duo.rs).
- **To verify:** `golden::every_device_sounds_as_recorded` passes unchanged (bit-identical sound), the full suite passes; no 13/17/5 loop left in those files.

`src/engine.rs:2029, src/fx2.rs:32, src/grain.rs:551, src/inst.rs:955, 1088, 1311, src/inst/duo.rs:165`: Same 13/17/5 shifts as `dsp_common::Rng` (engine.rs:2029 even has its zero guard); found by the read-only check of #906/#957. The 64-bit 13/7/17 xorshifts in clippanel, rackview, stress and transform are another generator and stay.

**Fix:** Use `crate::dsp_common::Rng` with the same nonzero seeds and the same draw order (`next()`/`bi()` are bit-identical for a nonzero seed); golden sound tests must stay identical.

### - [x] 966. prefs.rs has a fourth serde default returning true (`def_true`) beside model.rs's `yes` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 12:30 UTC, commit `364cf673` (Read-only check of fix run 8's cleanups)
- **Fixed:** 2026-12-23 19:08 UTC. prefs.rs's `def_true` is deleted; its five `#[serde(default = ...)]` attributes name `crate::model::yes` (now pub(crate), with a doc line), the same `-> bool { true }`; setting keys and the file format unchanged (src/prefs.rs, src/model.rs).
- **To verify:** Build, clippy and the full suite pass (the prefs load tests among them; the MCP restart timing test, flaky under load, passed on its re-runs).

`src/prefs.rs:234, src/model.rs:648`: #962 merged model.rs's three; prefs.rs:234 `def_true() -> bool { true }` is the same function.

**Fix:** Point prefs' attributes at one shared fn (e.g. `crate::model::yes`, made pub(crate)) and delete `def_true`; preference keys unchanged; prefs load tests cover it.

### - [x] 983. The ten devices now on craft-libs still have their old implementations in soundcraft-dsp, which the app can never reach (about 900 lines) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 18:55 UTC. The old implementations of the thirteen devices now on craft-libs are taken out (about 1,100 lines): ModFx (Chorus/Flanger), Phaser, RingMod, Gain, Trim, Invert, SignalGenerator, Dither, Maximizer (with its window_min test), the Eq1 alias, PitchShifter (soundcraft-dsp), and AbleCraft's own ToneEq (fx3), their instantiate arms, and golden.rs's moved_devices/move_report with the sentences naming it; every *_INFO/*_PARAMS static, ExpanderGate, design_eq1 and channel_phase stay; soundcraft-dsp's trait tests skip the ids it no longer makes; what became unused went too (soundcraft-dsp lints clean with -D warnings).
- **To verify:** `golden::every_device_sounds_as_recorded` and `craftfx::tests::a_key_drives_a_craft_device` pass, the full suite (1,105) and `cargo test -p soundcraft-dsp` (31) pass, `cargo clippy -p soundcraft-dsp --all-targets -- -D warnings` is clean.

`vendor/soundcraft-dsp/src/plugins.rs:54-80; plugins/modulation.rs:195-330 (ModFx), 357-462 (Phaser), 506-679 (RingMod); plugins/utility.rs:157-197 (Gain), 262-291 (Invert), 374-443 (SignalGenerator), 460-512 (Dither); plugins/dynamics.rs:562-736 (Maximizer) + 737-776 (its window_min test); plugins/eq.rs:145, 159-169 (Eq1); src/golden.rs:320-358 (moved_devices, move_report)`: Each CraftLibs move commit (624be855 ... 3902d657) added a craftfx arm in front of src/fx.rs:1429-1438 but deleted nothing; fx::create matches those ids before falling back to soundcraft_dsp::create (fx.rs:1538), so these structs are unreachable. Only the #[ignore] golden::move_report and soundcraft-dsp's own trait_default_tests (lib.rs:425-447, not run by CI) use them. docs/CRAFT-LIBS-REFACTOR.md rule 3: no old code stays beside the new. Must stay: every *_INFO / *_PARAMS static, ExpanderGate (strip.rs:75 ChannelStrip uses it), design_eq1 (the EQ 1-Band curve, devview.rs:247), channel_phase (ModDelay).

**Fix:** Delete them, their instantiate arms, the Maximizer window_min test, the Eq1 alias/impls, and moved_devices/move_report in golden.rs (plus the move_report sentences in golden.rs:10-12 and AUDIO-MATHS.md; its numbers are in the table already). Make trait_default_tests skip ids create() returns None for. Fix what clippy --all-targets -D warnings reports newly unused. Tests: golden every_device_sounds_as_recorded, a_key_drives_a_craft_device, the full suite, `cargo test -p soundcraft-dsp`.

### - [x] 984. Six craftfx mappings copy the same parameters one by one; one shared map over the device's own parameter list does it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:11 UTC. One `same_ids` map (each of the device's parameters set under its own id, in its order) replaces the hand-written copies for Expander / Gate, Maximizer, Ring Mod, Signal Generator, Dither and Gain; the key's length is worked out once (src/craftfx.rs).
- **To verify:** `golden::every_device_sounds_as_recorded` (unchanged) and `craftfx::tests::a_key_drives_a_craft_device` pass, with the full suite.

`src/craftfx.rs:157-159, 169-171, 181-183, 194-196, 205, 213-215, 122, 141, 90`: gate, maximizer, ring_mod, signal_generator, dither and gain each run `for id in [..] { fx.set_param(id, p.get(id).unwrap_or(0.0)) }` with exactly the device INFO's ids in order (checked against GATE_PARAMS, MAX_PARAMS, RING_PARAMS, GEN_PARAMS, DITHER_PARAMS, GAIN_PARAMS); phaser and flanger each define the same `let g = |id| p.get(id).unwrap_or(0.0)`.

**Fix:** `fn same_ids(p: &Params, fx: &mut dyn AudioEffect)` iterating `p.info.params` passed as the map for the six; optionally `fn get(p, id)` for phaser, flanger, eq_1band; compute `kn` once at craftfx.rs:90. Tests: golden every_device_sounds_as_recorded, a_key_drives_a_craft_device.

### - [x] 985. The list of moved devices is written twice (fx::create and golden::moved_devices) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:13 UTC. The devices on craft-libs are listed once: `craftfx::KINDS` and `craftfx::create(kind)`, which `fx::create` asks before its own match (the thirteen arms there are gone); golden's moved_devices went with #983 (src/craftfx.rs, src/fx.rs).
- **To verify:** `craftfx::tests::every_kind_is_made_on_craft_libs` (every KINDS entry made as its own device), `golden::every_device_sounds_as_recorded` and `craftfx::tests::a_key_drives_a_craft_device` pass, with the full suite.

`src/fx.rs:1428-1438; src/golden.rs:320-324, 338-340`: The ten kinds on craft-libs are match arms in fx::create and again in golden::moved_devices, so an 11th move edits both; move_report rebuilds all ten old devices 21 times to find one.

**Fix:** `pub const KINDS` and `pub fn create(kind) -> Option<CraftFx>` in craftfx; fx::create checks it once before its match (ids disjoint). If golden keeps any per-kind loop, iterate craftfx::KINDS. (Goes with the deletion of move_report above.) Tests: golden every_device_sounds_as_recorded, a_key_drives_a_craft_device.

### - [x] 986. Stereo Utility's Balance hand-writes the mixer's pan law, which now comes from craft-libs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:15 UTC. Stereo Utility's Balance uses the mixer's balance law, `engine::pan_gains` (craft-libs' `PanLaw::Zero`, now pub(crate)), instead of writing the formula again; Balance is -50..50 so its value -1..1 is finite and in range: the same gains (src/fx.rs, src/engine.rs).
- **To verify:** `engine::pan_law_tests::the_mixer_pan_keeps_its_gains` and `golden::every_device_sounds_as_recorded` (stereo_utility unchanged) pass, with the full suite.

`src/fx.rs:601-602; src/engine.rs:4955-4959`: Utility computes `((1.0 - bal).min(1.0), (1.0 + bal).min(1.0))`; bal is clamped to [-1, 1] and finite (Params::set). engine::pan_gains is craft_audio_dsp::pan::gains(PanLaw::Zero), and engine::pan_law_tests asserts it is bit-equal to this formula for -1.2..1.2: an exact swap. (multisamp.rs:65-66 takes a raw value that could be NaN: left out.)

**Fix:** Make engine::pan_gains pub(crate) and use it at fx.rs:602. Tests: engine::pan_law_tests::the_mixer_pan_keeps_its_gains, golden every_device_sounds_as_recorded (stereo_utility).

### - [x] 987. Coeffs::design narrows the craft-libs coefficients to f32 and checks them for NaN in two copied blocks (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:20 UTC. `Coeffs::design` gets the craft-libs design from one match (the RBJ shapes, or the order-1 Butterworth) and narrows it to f32 and checks it for NaN once, instead of in two copied blocks (vendor/soundcraft-dsp/src/biquad.rs).
- **To verify:** `fx3::craft_biquad_tests` and `golden::every_device_sounds_as_recorded` (bit-identical) pass, `cargo test -p soundcraft-dsp` (31) and its clippy pass, with the full suite.

`vendor/soundcraft-dsp/src/biquad.rs:68-72, 77-80`: The second-order and the first-order branch (6f9ef121) each end by building `Coeffs { b0: r.b0 as f32, ... }` from a craft `Rbj` and returning it if finite, else IDENTITY; only how `r` is obtained differs.

**Fix:** `let r = match shape { Some(s) => Rbj::design(...), None => craft_audio_dsp::design::design(&spec, sr).as_slice().first().copied().unwrap_or(Rbj::IDENTITY) };` then narrow and check once. Tests: fx3::craft_biquad_tests, golden every_device_sounds_as_recorded (bit-identical), `cargo test -p soundcraft-dsp`.

### - [x] 988. soundcraft_dsp::is_generator has no caller (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:18 UTC. `soundcraft_dsp::is_generator` and its doc line are deleted; nothing called it (AbleCraft decides in engine.rs) (vendor/soundcraft-dsp/src/lib.rs).
- **To verify:** Build, clippy --all-targets (AbleCraft and soundcraft-dsp, -D warnings) and the full suite pass.

`vendor/soundcraft-dsp/src/lib.rs:395-398`: `pub fn is_generator(id) -> bool { id == "signal_generator" }`: nothing calls it (AbleCraft decides at engine.rs:6110); pub in a library, so dead_code never flags it.

**Fix:** Delete it and its doc line. Build, clippy --all-targets, the full suite.

### - [x] 989. docs/AUDIO-MATHS.md contradicts itself and the code in three places since the CraftLibs move (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:23 UTC. docs/AUDIO-MATHS.md agrees with itself and the code: the first table is headed as the result of the FFT and filter-design move (2026-11-29), pointing to the later sections; the first-order row names craft-libs' `design::design` (Butterworth order 1, the same coefficients within 2e-6); the parenthesis about files still on disk is gone (they are). Doc only.
- **To verify:** The diff touches only docs/AUDIO-MATHS.md; the full suite passes.

`docs/AUDIO-MATHS.md:51, 17-24, 172-175`: (1) Row 51 says the first-order sections are SoundCraft's own (craft-libs has none); since 6f9ef121 they come from craft_audio_dsp::design, as the same file's helpers table says. (2) 'Result after the move: every other device 0 (bit for bit)' is out of date (Pedal 1.2e-4 from the biquad-state move; ten devices re-recorded). (3) 'The files are still on disk... can be deleted by hand': meter.rs, spectrum.rs, pitch_detect.rs, pan.rs, offline.rs are gone.

**Fix:** Doc only: row 51 -> craft-libs' design::design, Butterworth order 1 (same coefficients within 2e-6, 2026-12-23); head the first table 'Result after the FFT and filter-design move (2026-11-29)' with a pointer to the later sections; delete the parenthesis.

### - [x] 990. golden.rs's header and CRAFT-LIBS-REFACTOR.md section 2.2 still describe the plan from before 2026-12-23 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:25 UTC. golden.rs's header says the devices moved onto craft-libs' effects were recorded again on purpose and its example names `phaser,flanger`; CRAFT-LIBS-REFACTOR.md section 2.2's built-in effects row says they moved where craft-audio-dsp has a matching effect (the person, 2026-12-23), the rest kept with reasons in AUDIO-MATHS.md. Comment and doc only.
- **To verify:** The diff touches a comment in src/golden.rs and one row in docs/CRAFT-LIBS-REFACTOR.md; build, clippy and the full suite pass.

`src/golden.rs:3-5, 9; docs/CRAFT-LIBS-REFACTOR.md:94`: golden.rs says devices.json was recorded before the maths moved, but the devices moved onto craft effects were re-recorded; its example ABLECRAFT_WRITE_GOLDEN_ONLY=phaser,chorus names chorus, which never moved. CRAFT-LIBS-REFACTOR.md:94 still says built-in effects are 'keep (person: keep the sound)', against the person's 2026-12-23 decision recorded in the task list.

**Fix:** Comment/doc only: golden.rs says the devices moved onto craft-libs' effects (src/craftfx.rs) were recorded again on purpose (docs/AUDIO-MATHS.md), example `phaser,flanger`; CRAFT-LIBS-REFACTOR.md:94 -> moved where craft-audio-dsp has a matching effect (person, 2026-12-23), the rest kept with reasons in AUDIO-MATHS.md.

### - [x] 991. craft_biquad_tests' module doc describes only one of its two tests (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:27 UTC. `craft_biquad_tests`' module doc names both its tests: the first-order sections keep their coefficients, and the filter section takes hand-written coefficients at once and resets on a non-finite sample (src/fx3.rs). Comment only.
- **To verify:** The diff touches only that doc comment; build, clippy and the full suite pass.

`src/fx3.rs:1065-1069`: The doc above `mod craft_biquad_tests` describes the running-state test only; 6f9ef121 added first_order_sections_keep_their_coefficients under it.

**Fix:** Widen the module doc to name both (first-order designs keep their coefficients; the filter section takes hand-written coefficients at once and resets on a non-finite sample). Comment only.
