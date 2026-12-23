# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(105).md`](../ISSUES(105).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [ ] 876. Effect test helpers copied between test modules (Low)
- **Status:** Validation 2026-12-23: the shared `test_util` helpers match the old copies, but an identical `crossings` copy is left at src/drumsamp.rs:351; switch it to `dsp_common::test_util::crossings`.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:13 UTC. A test-only `dsp_common::test_util` holds `run_at(p, sr, input)` (blocks of 512), `run_once(p, input)` (one block at 48 kHz), `sine` and `crossings`. fx4's `tests` and `timing_tests` use `run_at` and `sine` (their copies gone); fx3's and fx5's `run` are `run_once`; duo's and cycleblend's `crossings` are the shared one. Tests only (the seven fx4 test modules left as separate modules).
- **To verify:** the same test count passes (1042, as before), with clippy.

`src/fx4.rs:2139`: In fx4, `timing_tests::run(p, sr, input)` (2139) is `tests::run(p, input)` (1810) with a rate argument, and `sine` is identical at 1806 and 2150; `fx3::tests::run` (src/fx3.rs:865) equals `fx5::tests::run` (src/fx5.rs:571); `crossings` is identical at src/inst/duo.rs:515 and src/cycleblend.rs:999. fx4 has seven separate test modules.

**Fix:** One `run(p, sr, input)` and one `sine` in fx4's `mod tests`, used by the other fx4 test modules (optionally merged); one shared `run` and `crossings` for fx3/fx5/duo/cycleblend (e.g. a cfg(test) module in dsp_common). Check: the same test count passes.

### - [ ] 882. Delay Compensation key is unpacked into pdc_compute three times (Low)
- **Status:** Validation 2026-12-23: the refactor is pure, but `pdc_for_key` went in between `pdc_compute`'s doc comment and `pdc_compute` (src/engine.rs:1148-1164): the 'Works out the waits...' paragraph now sits on `pdc_for_key` and `pdc_compute` has no doc. Move it back above `pdc_compute`.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:32 UTC. As the Fix line: `pdc_for_key(song, bp, key)` next to `pdc_compute` unpacks the key, works out the Delay Compensation and gives it the key; `plan_for`, `serve_pdc` and the offline branch use it (the same allocations as before: the key is cloned where it was) (src/engine.rs). Pure cleanup.
- **To verify:** the delay compensation tests and `a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread` pass unchanged, with clippy and the full suite.

`src/engine.rs:3091`: The same slice-the-key, pdc_compute, set p.key lines at src/engine.rs:3090-3092 (plan_for), 3113-3115 (serve_pdc) and 3737-3739 (offline branch); the key layout is repeated at every site. None is real-time.

**Fix:** `fn pdc_for_key(song, bp, key) -> Pdc` next to pdc_key_into, used by all three (no new allocation). Check: the delay compensation tests and a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread.

### - [x] 893. Crate-wide allow(dead_code) hides 12 functions nothing calls (Low)

- **Status:** Fixed in part (the twelve deleted; the crate-wide allow stays)
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:09 UTC. The twelve are deleted: `widgets::setup_style`, `KNOB`, `SLOT`, `stop_square`, `menus::MENU_TXT`, `controlbar::pos_digits`, `App::held_keys_empty`, `song_scale_label`, `preview_sample`, `commit_groove`, `pr_zoom_at` and `settle_pending` (its doc's point added to `settle_pending_as`'s). Fixed in part: the crate-wide `allow(dead_code)` stays for now - turning it off needs `cargo check` on Linux and macOS to find their cfg-only items, which this Windows run can't do, and a guess would turn CI red.
- **To verify:** the build, clippy and the full suite pass; for the rest, a run that can check Linux and macOS drops the lint and lists what is left.

`src/main.rs:6`: Only definitions found for widgets::setup_style (src/widgets.rs:283-317), widgets::KNOB (193), widgets::SLOT (147), widgets::stop_square (767), menus::MENU_TXT (src/menus.rs:9), controlbar::pos_digits (src/controlbar.rs:1246-1254), App::held_keys_empty (src/app.rs:2317), App::song_scale_label (2466), App::preview_sample (3858), App::commit_groove (5417-5425), App::pr_zoom_at (src/detail.rs:1595) and App::settle_pending (src/app.rs:1797; callers use settle_pending_as).

**Fix:** Delete them (move settle_pending's doc onto settle_pending_as). Drop dead_code from the allow at main.rs:6 locally and run cargo check --all-targets on Windows and Linux to list the rest; delete those too, giving cfg-only items their cfg_attr; then keep the lint on. Check: clippy -D warnings and the tests.

### - [ ] 895. The same drag-to-change, double-click-to-reset field logic is written 10 times (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/arrange.rs:3014`: arrange vol_bar/pan_bar/send_bar (src/arrange.rs:3014-3024, 3078-3088, 3108-3118); session track delay, volume, split pan (src/session.rs:1426-1438, 1616-1628, 1631-1653); rackview chain volume/pan (src/rackview.rs:184-198, 201-214); kitview send (src/kitview.rs:546-558); drumbusview arrow and value box (src/drumbusview.rs:102-111, 131-145). Only factors, range and reset differ.

**Fix:** One pure `widgets::drag_or_reset(resp, v, per_pt, range, reset) -> Option<f32>`; each caller keeps its interact, painting, ids and hint (look and screen-reader tree unchanged). Add a unit test via testui::Harness. Check: the rackview, kitview and session strip tests.

### - [ ] 896. Drag pixels to whole steps with a stored remainder is written 4 times (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Note:** 2026-12-23 00:20 UTC (Fix run 7). Skipped as not a pure cleanup: the clip panel's drag fields and the envelope length keep a drag's leftover pixels for the next drag, and the shared helper would clear them when a drag stops, as the control bar does - a change in how those fields respond. For the person to decide, or a fix run that may change behaviour.

`src/controlbar.rs:56`: controlbar drag_steps (src/controlbar.rs:62-72, cleared on drag stop), clippanel drag_field (src/clippanel.rs:72-79, never cleared), clippanel pitch box (830-845), detail envelope length (src/detail.rs:1224-1233, never cleared).

**Fix:** One `widgets::drag_step_count(ui, resp, key, dy, px) -> i32` that clears on drag stop, used by all four (the two that never cleared now match the control bar's documented behaviour). Test: drag 2.5 steps, let go, drag 0.6: 2 then 0. Check: the control bar target test.

### - [ ] 897. The chooser chevron is drawn by the same polyline in 5 places (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/controlbar.rs:102`: src/controlbar.rs:103 (chooser_arrow, used 6 times), src/clippanel.rs:100 and 1262, src/session.rs:2014, src/detail.rs:1138 (width 1.3; others 1.4).

**Fix:** Move it to `widgets::chevron(painter, c, col, width)` and use it everywhere (detail keeps 1.3). Check: --screenshot captures unchanged.

### - [ ] 901. Workflow repeats the build-error step 3 times and the apt list twice, with dead matrix.arch terms (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`.github/workflows/build.yml:47`: 'Show the build errors' at build.yml:47-53, 94-100, 140-147 differs only in grep words; the apt-get list is at 78-83 and 176-182; the linux and windows concurrency groups (64, 114) contain a matrix.arch term that is always empty.

**Fix:** tools/show-build-errors.sh (extra pattern as $1) and tools/install-linux-deps.sh called from the steps; drop the matrix.arch term. Check: same job names and groups, all four platforms green.

### - [ ] 902. Two MCP check scripts repeat the same start-AbleCraft code (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`tools/mcp-batch-undo-check.py:7`: tools/mcp-check.py:7-27 and tools/mcp-batch-undo-check.py:7-35 write the same config, start the exe, poll the port and clean up the same way (59-66 and the matching finally).

**Fix:** tools/ablecraft_home.py with a `started(..)` context manager used by both with today's values. Check: python tools/mcp-check-test.py prints PASS; both scripts pass against the release build.

### - [ ] 903. Forwarding-only wrappers and local aliases in widgets.rs (Low)

- **Status:** Open
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)

`src/widgets.rs:674`: widgets::fader (src/widgets.rs:674-676) only calls fader_levels(.., None) (callers session.rs:762 and a test); text_on (219-221) only returns theme::on_fill(bg) (27 callers, while 21 places call on_fill directly); `let to_t = meter_t; let from_t = meter_db;` (682-683) only rename.

**Fix:** One `fader` with the rms parameter; drop the aliases; replace text_on with theme::on_fill and delete it. Check: a_fader_with_no_travel_stays_put, every_button_label_reads_in_every_theme, full cargo test.

### - [ ] 905. About 50 tests still build temp folders by hand instead of `TestDir` (Low)

- **Status:** Open
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))

`src/app.rs:8722, 9153, 9347, 9416, 9494, 9685, 10150; src/engine.rs:10138-10263, 12402; src/library.rs:192, 730, 781, 1802; src/mcp.rs:776-1045; src/sfz.rs:510, 531, 609; src/plugins.rs:1100-1142; src/codec_tests.rs:133`: #873 moved the tests it listed onto `crate::test_dir::TestDir`, but these still build `temp_dir().join(..process::id())` and remove it by hand (or not at all), the same pattern #873 removed: duplicate setup, and a failed assertion leaves the folder behind.

**Fix:** Use `TestDir` (bind it for the test's life, `let (_dir, p) = ...` where a path is needed). Tests only; every assertion unchanged; the full suite covers it.

### - [x] 906. Six more inline xorshift32 copies beside `dsp_common::Rng` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))
- **Fixed:** 2026-12-23 10:44 UTC. The six written-out xorshift32 loops (app.rs two tests, convert.rs, fft.rs, stems.rs two tests: all in tests) use `crate::dsp_common::Rng` with the same nonzero seeds, `next()`/`bi()` giving the same numbers, each still drawn every sample.
- **To verify:** Build, clippy and the full suite pass (the six tests use the same signals); no `<< 13` loop left in those files.

`src/app.rs:9249, 9461 (tests); src/convert.rs:316; src/fft.rs:107; src/stems.rs:209, 259`: #875 moved its listed sites onto `dsp_common::Rng`; these six are the same shift-13/17/5 loop written out again.

**Fix:** Use `crate::dsp_common::Rng` with the same nonzero seeds (`next()` is bit-identical for a nonzero seed). Sound-affecting sites (convert dither, stems) must render bit-identically: the golden tests and the codec tests cover them.

### - [x] 907. Leftovers of #870 and #891: convo sizes by the first channel inline; five local imports still name `Relaxed` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))
- **Fixed:** 2026-12-23 10:49 UTC. The Convolution Reverb sizes its block with `dsp_common::io_size` (the shortest channel, as the other effects do; the same for the equal channels the engine passes), and the five local `Ordering` imports in engine.rs no longer list `Relaxed`, imported at the top (src/convo.rs, src/engine.rs).
- **To verify:** Build, clippy and the full suite pass, the golden sounds (Convolution Reverb) unchanged.

`src/convo.rs:551; src/engine.rs:809, 840, 855, 3589, 6722`: `convo.rs:551` works out the block size from the first channel by hand where the other effect files now call `dsp_common::io_size`. In engine.rs `Relaxed` is now imported at the top (#891), but five local `use` lines still list it beside `Acquire`/`Release`.

**Fix:** Call `io_size` in convo (same result for the equal-length channels the engine passes); drop `Relaxed` from the five local imports. The full suite and the golden tests cover both.

### - [ ] 940. Adding a scene at the end when a track has no empty slot is written three times (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/app.rs:2372, 2402, 3859`: capture_midi (2372-2378), session_record (2402-2408) and slot_for_drop (3859-3865) run the same arm: `None => { self.song.scenes.push(Scene::new(format!("{}", self.song.scenes.len() + 1))); self.song.fix(); self.song.scenes.len() - 1 }`. Other scene inserts differ (index, tempo, 'Captured', editops.rs:526) and stay.

**Fix:** `fn append_scene(&mut self) -> usize` on App; `None => self.append_scene()` at the three sites. Covered by a_dropped_clip_keeps_a_filled_slot_and_the_row, capture_measures_a_note_held_across_play_or_stop, captured_clips_have_ids_of_their_own, stop_all_finishes_a_slot_recording.

### - [ ] 941. The clip panel's 'move to the next column' block is pasted five times with the same comment (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/clippanel.rs:346, 697, 812, 1011, 1134`: Each section repeats `if shown { col_y[cur_c] = y; let c = sec_i % ncols; sec_i += 1; cur_c = c; (x, w, half, lx, rx) = place(c); y = col_y[c]; }` under the same comment; the last copy leaves out `sec_i += 1`, but sec_i is never read after it, so adding it changes nothing.

**Fix:** A small local `struct Cols { col_y, sec_i, cur }` with `fn next(&mut self, y: &mut f32) -> usize` (save y, move on, load the new column's y); each site `if shown { let c = cols.next(&mut y); (x, w, half, lx, rx) = place(c); }`; the comment once on `next`; 1173 becomes `cols.col_y[cols.cur] = y`. Covered by the clippanel tests and the --screenshot clip panel captures (must be pixel-identical).

### - [ ] 942. Right-clicking a track header: the 'keep the picked tracks, or pick this one' block is written three times (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/arrange.rs:2573, 2600; src/session.rs:953`: Arrangement header body, its grey height-drag area and the Session header each run `if resp.secondary_clicked() { let keep = matches!(tr, TrackRef::Track(ti) if self.selected_tracks().contains(&ti)); if !keep { self.sel.set_track(tr); self.sel_more.clear(); } }`.

**Fix:** `fn pick_for_track_menu(&mut self, tr: TrackRef)` on App (Session's comment as its doc), called at the three sites. Add a short Harness test: right-click one of two picked tracks, both stay picked.

### - [ ] 943. A return's letter `(b'A' + i as u8 % 26) as char` is typed out at about a dozen sites; the track-number label match twice (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/arrange.rs:2250, 2854, 2935; src/detail.rs:1167; src/session.rs:1499, 1540, 2198, 2348; src/app.rs:6978; src/model.rs:1022, 3401, 5221, 5358`: The same expression turns return index i into A..Z. The activator label match (Track -> i+1, Return -> letter, Master -> empty) is the same at arrange.rs:2854-2858 and session.rs:2348-2352. arrange.rs:2250 and detail.rs:1167 build 'Send X', which AutoTarget::Send(i).name() returns. Leave session.rs:1529 out: `(k % 26) as u8` on a usize differs for k >= 256.

**Fix:** `pub fn return_letter(i: usize) -> char` in model.rs used at every listed site (not session.rs:1529); `fn track_number(tr: TrackRef) -> String` for the two activator labels. Screen-reader labels unchanged: covered by the_strips_solo_and_arm_are_named_and_answer_clicks, the automation chooser tests, the screenshots.

### - [x] 944. Engine::has_stream duplicates Engine::is_open; Engine::nudge is only called by a test (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:31 UTC. `Engine::has_stream` is gone (its doc moved onto `is_open`, which app.rs now calls), and so is `Engine::nudge`: the Tempo Nudge test reads `engine.readout().nudge()` (src/engine.rs, src/app.rs, src/dialogs.rs).
- **To verify:** The build, clippy and the full suite (the Tempo Nudge test in dialogs.rs) pass; no `has_stream` or `Engine::nudge` left.

`src/engine.rs:6778, 6922, 6840; src/app.rs:7339; src/dialogs.rs:1325`: has_stream and is_open are both `self.stream.is_some()`; has_stream has one caller (app.rs:7339). Engine::nudge only forwards to `self.readout.nudge()`; its only caller is the test at dialogs.rs:1325.

**Fix:** Delete has_stream (its doc 'Whether a sound card is asking the engine for sound.' moves onto is_open, which has none) and call is_open at app.rs:7339; delete Engine::nudge, dialogs.rs:1325 uses `app.engine.readout().nudge()`. Covered by the build, clippy, the dialogs Tempo Nudge test.

### - [ ] 945. Mixing a stereo pair into the Ext. Out sends is written three times in the engine (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/engine.rs:4098, 4624, 5889`: Track Ext. Out, return Ext. Out and the External Effect device each compute `pair = (x as usize).min(EXT_CH / 2 - 1)` and add `src[c][i]` into `ext_send[pair*2+c][i]`; only the source and where the pair comes from differ. A free function adds the same samples in the same order with no allocation: bit-identical.

**Fix:** `fn add_to_ext_pair(ext_send: &mut [Vec<f32>], pair: usize, src: &[Vec<f32>], n: usize)` (clamps the pair) beside mix_out, called at the three sites. Covered by the_external_effect_sends_out_and_returns_from_the_card, the Ext. Out checks in return_and_main_tests, the golden tests and a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread.

### - [x] 946. Four doc comments sit on the wrong item or hold a leftover fragment (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:34 UTC. Each paragraph moved onto its own item: `bbs_field` (controlbar.rs), `snap_px` (detail.rs), `device_ids` (engine.rs); the lowercase fragment before `recovery`'s doc became its last sentence (app.rs). Comments only.
- **To verify:** The diff shows only /// lines; build, clippy and the full suite pass.

`src/controlbar.rs:137, src/detail.rs:17, src/engine.rs:5279, src/app.rs:625`: (1) controlbar.rs:137-139 bbs_field's doc is glued onto `const MAX_BARS`; bbs_field (156) keeps only its `reset` line. (2) detail.rs:17 snap_px's doc sits on CTRL_COL_W; snap_px (23) has none. (3) engine.rs:5279-5280 device_ids' doc starts faults' doc; device_ids (5303) has none. (4) app.rs:625 a lowercase fragment 'held open while this copy runs, so other copies know its autosave is not a crash' before `recovery`'s doc.

**Fix:** Comment-only moves: each paragraph onto its own item; merge or delete the app.rs:625 fragment. The diff shows only /// lines.

### - [ ] 947. craftdlg::info rebuilds panel()'s frame and question_detail's muted-lines loop (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/craftdlg.rs:120, 143, 75, 130`: info (120-139) is the same DialogFrame + Close footer that panel (143-151) builds, and its `for (text, muted) in lines` loop (130-137) copies question_detail's (75-82). Text, widths (460/440) and footer unchanged.

**Fix:** `fn show_lines(ui, lines: &[(&str, bool)])` used by question_detail and info; info becomes `panel(ui, title, close, |ui| { ui.set_max_width(460.0); Text::new(heading.to_owned()).show(ui); show_lines(ui, lines); })`. Covered by the craft dialog tests in dialogs.rs and the screenshots; the AccessKit tree is the same.

### - [ ] 948. Double-click-to-default for device curve handles is written three times in devview (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/devview.rs:265, 322, 417`: The EQ band handle, the Auto Filter handle and the dynamics threshold each run `if let Some(k) = pidx(d, name) && let Some(def) = d.info().map(|i| i.params[k].default) { edits.push((k, def)); }` over their names.

**Fix:** `fn push_defaults(d: &Device, names: &[&str], edits: &mut Vec<(usize, f32)>)` beside pidx/pval, called in the three double_clicked branches. Covered by every_device_panel_draws_with_no_sound; add a one-line Harness double-click check.

### - [ ] 949. The root-note menu and the clip grid menu are each written twice (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/clippanel.rs:583, 925, 1264; src/controlbar.rs:645`: The root-note popup body is the same in the clip panel (NOTE_NAMES) and the control bar (NOTE_NAMES_DUAL), only the name list differs. The grid popup `for (lab, g) in GRIDS {...}` is the same at clippanel.rs:925-931 and 1264-1270. The scale menus differ and stay.

**Fix:** `fn key_menu_items(&mut self, ui, names: &[&str])` and `fn grid_menu_items(&mut self, ui)` on App, called inside the existing Popup closures; each site keeps its own chooser, id and hint. Covered by the_control_bars_targets_are_named_and_answer_clicks_and_drags, the clip panel tests, the screenshots.

### - [ ] 950. The piano roll's fold-to-scale and fold-to-clip-pitches row lists are worked out twice (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/detail.rs:1027, 1680`: On a clip switch (1027-1039) pr_top is set from the count of fold rows, built by the same rules (mode 2: lowest..highest pitch ±13, default 41..89, filtered by ks.has; mode 1: sorted dedup pitches) as fold_rows (1680-1693, which also has a drum-map arm that stays).

**Fix:** `fn fold_pitches(clip: &Clip, mode: u8, ks: &KeyScale) -> Vec<u8>` (modes 1 and 2) used in fold_rows' 1/2 arms and at 1027-1039. Covered by folding_to_the_scale_copies_no_set and a_horizontal_zoom_only_changes_the_time_scale.

### - [x] 951. Nine test-only Plugin stubs repeat the same no-op methods (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 11:03 UTC. A `cfg(test)` `stub_basics!(info)` macro in src/engine.rs writes the stubs' info, empty prepare, `set_param -> false` and `param -> None`; the nine stubs (Count, Breaks, NanUntilReset, Holds, BreaksOnNote, BreaksOnReset, BreaksOnNotesOff, Rises, Level) use it and keep their own `reset` and the method under test. Test code only.
- **To verify:** Build, clippy and the full suite pass, the same 1,077 tests (the panic, NaN, reset-retry, latency and note-off tests included).

`src/engine.rs:11724, 11746, 11822, 11881, 11905, 11926, 13133, 13265, 8191`: Every stub in panic_tests, lag_room_tests and the note-off test writes out `info`, empty `prepare`, empty `reset`, `set_param -> false`, `param -> None`, then the method under test. Test code only.

**Fix:** A cfg(test) `stub_basics!($info)` macro for info/prepare/set_param/param (reset left out so NanUntilReset and BreaksOnReset keep theirs). The same test count passes, including the panic, NaN, reset-retry and latency tests.

### - [x] 952. single.rs tests build the same per-OS test socket name 8 times and repeat the 'wait for the intake' loop 4 times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 11:00 UTC. Two test helpers at the foot of src/single.rs: `test_name(prefix)` gives the test's own per-OS socket name (the nine copies of the tag and the Windows/Unix closures are gone) and `wait_for(&intake)` the 3-second wait for the intake (four copies). Test code only.
- **To verify:** Build, clippy and the full suite pass; the 14 single-instance tests passed three runs in a row (on Windows; Linux and the Macs in CI).

`src/single.rs:595-605, 633-643, 671-675, 696-706, 732-742, 778-788, 815-825, 908-918; loops 714-720, 763-769, 796-802, 840-846`: Every hand-over test writes the same `tag = format!("<prefix>-{pid}-{nanos % 1e9}")` and a #[cfg(windows)] closure (GenericNamespaced `ablecraft-test-{tag}`) plus a #[cfg(not(windows))] one (temp_dir()/ablecraft-test-{tag}.sock, GenericFilePath); copies differ only in the prefix. The 'up to 300 x 10 ms: extend got with intake.take(), stop once non-empty' loop is identical at 714, 763, 796, 840 (615 also tracks `front`, 754-760 never breaks: not the same). Tests only.

**Fix:** A file-level #[cfg(test)] `fn test_socket(prefix: &str) -> impl Fn() -> Name<'static> + Clone` holding both cfg arms (keeps the pid/nanos format; 595 passes ""), and #[cfg(test)] `fn intake_until_some(intake: &FileIntake) -> Vec<Intake>` for the four identical loops; `mod tests` and `mod ack_tests` use them. Covered by the single.rs tests themselves on Windows and Linux CI.

### - [x] 953. netsync tests write the same poll-until-true closure three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:54 UTC. One `fn wait(f: impl Fn() -> bool) -> bool` (5 s, every 10 ms) in netsync's `mod tests` replaces the three closures; `wait(&|| ..., 5)` became `wait(|| ...)` (src/netsync.rs).
- **To verify:** Build, clippy and the full suite pass (`two_copies_find_each_other_and_share_the_tempo`, `a_copy_joining_later_takes_the_sessions_tempo`, `a_flooded_copy_still_sends`).

`src/netsync.rs:894-900, 917-923, 954-960`: `let wait = |f: &dyn Fn() -> bool, secs| { ...sleep 10 ms until f() or secs... f() }` in three tests; the first has 5 s fixed, the others are always called with 5.

**Fix:** One `fn wait(f: impl Fn() -> bool) -> bool` (5 s, 10 ms) in netsync's `mod tests`; `wait(&|| ..., 5)` becomes `wait(|| ...)`. Covered by two_copies_find_each_other_and_share_the_tempo, a_copy_joining_later_takes_the_sessions_tempo, a_flooded_copy_still_sends.

### - [ ] 954. The 'folder beside the Set for rendered audio' block and the file-name cleaner are copied into every render command (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/editops.rs:619-625, 729-735, 936-942; src/app.rs:5266-5271, 5378-5383, 6850-6856, 4796`: Slice (Sliced), Separate Stems (Separated), Consolidate (Consolidated), Freeze (Frozen), Bounce (Bounced) and Record (Recorded) each write `match &self.path { Some(p) => p.parent().map(|d| d.join("Samples").join(X)).unwrap_or_else(|| app_dir().join(X)), None => app_dir().join(X) }; let _ = create_dir_all(&dir);` and the same `safe` name map (alphanumeric, space, '-' kept, else '_'). Only the folder name differs; the stamps differ and stay. app.rs:4796 is the same cleaner plus `.trim()`.

**Fix:** `fn render_dir(&self, sub: &str) -> PathBuf` on App in editops.rs beside file_stamp (makes the folder, errors ignored as now) and a free `fn safe_file_name(s: &str) -> String`; the six sites call them; 4796 becomes `safe_file_name(s).trim().to_string()`. File names and folders byte-identical. Covered by the slice, separate-stems, consolidate and freeze/bounce tests.

### - [x] 955. save_device_preset and save_groove repeat the 'clean name, find a free numbered file' code (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 11:09 UTC. One `free_path(dir, name, fallback, ext)` makes the folder, cleans the name (the fallback word when nothing is left) and finds a free numbered file; `save_device_preset` ("Preset", PRESET_EXT) and `save_groove` ("Groove", GROOVE_EXT) call it (src/library.rs).
- **To verify:** Build, clippy and the full suite pass, the library save tests and the new `library::free_path_tests::a_taken_name_gets_a_number` ('Bass', then 'Bass 2'; the fallback word) included.

`src/library.rs:497-506, 684-693`: Both create_dir_all with the same error text, strip `\/:*?"<>|`, fall back to a word when empty, try `{base}.{EXT}`, then `{base} 2.{EXT}`... and return the stem. They differ only in the fallback word ("Preset"/"Groove") and extension (PRESET_EXT/GROOVE_EXT).

**Fix:** `fn free_path(dir: &Path, name: &str, fallback: &str, ext: &str) -> Result<(PathBuf, String), String>` called by both with today's word and extension. Covered by the library save tests; add a two-saves-give-'X'-and-'X 2' unit test if none exists.

### - [x] 956. read_sfz_text copies files::read_text_limited apart from its message and its non-UTF-8 handling (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 11:06 UTC. `files::read_bytes_limited(path, limit, too_big)` holds the byte reading (refused past the limit before and after reading, "{path}: {too_big} (more than N MB)"); `read_text_limited` adds its UTF-8 check and `read_sfz_text` its Latin-1 fallback, messages unchanged (src/files.rs, src/sfz.rs).
- **To verify:** Build, clippy and the full suite pass (`files::text_past_the_limit_is_refused`, `sfz::a_huge_sfz_is_refused_before_it_is_read`).

`src/sfz.rs:306-322, src/files.rs:11-23`: Both refuse a metadata length over the limit, read at most limit+1 bytes with take(), and refuse again if more came. Differences: the too-big message ('too big to be an SFZ file' vs 'too big to open'), and sfz reads non-UTF-8 as Latin-1 where files errors 'not a text file'. Sharing only the byte-reading part keeps both.

**Fix:** `pub fn read_bytes_limited(path, limit, too_big: &str) -> Result<Vec<u8>, String>` in files.rs formatting "{path}: {too_big} (more than {} MB)"; read_text_limited = it + its UTF-8 check; read_sfz_text = it + the Latin-1 fallback. Messages unchanged. Covered by files::text_past_the_limit_is_refused and sfz::a_huge_sfz_is_refused_before_it_is_read.

### - [x] 957. The Drum Sampler's noise() is another inline xorshift32 copy of dsp_common::Rng (missed by #906) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:46 UTC. The Drum Sampler's `rng` is a `crate::dsp_common::Rng` seeded 0x9e37_79b9 (nonzero: bit-identical), `noise()` is deleted and its one caller uses `self.rng.bi()` (src/drumsamp.rs).
- **To verify:** Build, clippy and the full suite pass, `golden::every_device_sounds_as_recorded` (the Drum Sampler unchanged) and `drumsamp::the_pitch_envelope_and_effects_change_the_hit` included.

`src/drumsamp.rs:61, 68, 82-87, 180`: `noise()` is exactly `dsp_common::Rng::bi()` on a u32 field seeded 0x9e37_79b9 (nonzero, so Rng's zero guard never fires: bit-identical). Only caller drumsamp.rs:180.

**Fix:** Field `rng: crate::dsp_common::Rng` initialised `Rng(0x9e37_79b9)`, delete `noise`, call `self.rng.bi()` at 180 (reset() still leaves rng alone). Covered by golden::every_device_sounds_as_recorded and drumsamp::the_pitch_envelope_and_effects_change_the_hit. Can go with #906.

### - [x] 958. Five more doc comments sit on the wrong item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:37 UTC. Each paragraph moved unchanged onto its own item: `sfz::load`, `the_first_scan_never_holds_up_the_window` (plugins.rs), `Song::renumber_scenes` (model.rs), `comments_and_loop_points_are_read` (sfz.rs), `consolidated_warped_audio_stays_warped` (editops.rs). Comments only.
- **To verify:** The diff shows only moved /// lines; build, clippy and the full suite pass.

`src/sfz.rs:301-302, src/plugins.rs:925-927, src/model.rs:3299-3301, src/sfz.rs:414-415, src/editops.rs:1165`: (1) sfz.rs:301-302 'Builds the instrument at `path` as one Multi Sampler...' sits above SFZ_LIMIT; `pub fn load` (324) has none. (2) plugins.rs:925-927 'With no saved list, the first scan runs on a thread of its own... (#652)' sits on a_rescan_never_holds_up_the_window; the_first_scan_never_holds_up_the_window (1015) has none. (3) model.rs:3299-3301 'Scenes from row `from` on moved by `shift` rows... (#542)' starts delete_scene's doc; renumber_scenes (3328) has none. (4) sfz.rs:414-415 'A `//` comment holding `/*`... (#374/#375)' starts one_shot_regions_are_read's doc; comments_and_loop_points_are_read (429) has none. (5) editops.rs:1165 'Consolidated audio follows the tempo... (#153)' starts consolidated_envelopes_are_where_the_clips_play's doc; consolidated_warped_audio_stays_warped (1421) has none.

**Fix:** Move each paragraph unchanged onto its own item. Comments only; the diff shows only moved /// lines; clippy clean.

### - [x] 959. Two leftover doc lines: an orphan 'Swing grooves' line on TUNINGS and a repeated summary line on count_lines (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:39 UTC. The orphan 'Swing grooves' line on `TUNINGS` (model.rs) and the older one-line summary on `count_lines` (manual_pdf.rs) are deleted. Comments only.
- **To verify:** The diff shows two deleted /// lines; build, clippy and the full suite pass.

`src/model.rs:5049, src/manual_pdf.rs:348`: model.rs:5049 '/// Swing grooves for the browser...' opens TUNINGS' doc, though no swing-groove list exists any more. manual_pdf.rs:348 is an older one-line summary the next three lines restate in full.

**Fix:** Delete both lines. Comments only.

### - [ ] 960. capture-popups.py and single-instance-check.py carry the same control-channel call() and start-up poll (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`tools/capture-popups.py:24-34, 50-58; tools/single-instance-check.py:25-35, 42-54`: Both define `call(method, params)` (connect to 127.0.0.1:port, `auth {token}` and the request, return the auth error or the second line) and poll `call("app.state")` 60 x 0.5 s. Differences: socket timeout 20 s vs 10 s; single-instance-check keeps the last answer for its FAIL text. (#902 is the separate MCP pair.)

**Fix:** tools/control_channel.py with `call(port, token, method, params=None, timeout=10)` and `wait_started(port, token)` returning the last answer or None; each script passes its own timeout and keeps its own FAIL message. Run both against the release build and compare output.

### - [ ] 961. The first plug-in scan and Rescan start their thread with the same body (Low)

- **Status:** Open
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))

`src/plugins.rs:572-583, 611-623`: list_in and rescan_in spawn a named thread running `catch_unwind(scan).unwrap_or_default()`, set st.list, clear st.scanning, and on spawn failure log and clear st.scanning. Differences: thread name and log text ('scan'/'rescan'), rescan stores RESCAN_DONE = v.len() before setting the list and returns a bool.

**Fix:** `fn spawn_scan(st, what: &str, scan, done: fn(usize)) -> bool` naming the thread 'plug-in {what}', logging 'couldn't start the plug-in {what}: {e}', calling done(v.len()) before setting the list. Same order and texts. Covered by the_first_scan_never_holds_up_the_window and a_rescan_never_holds_up_the_window. (Touches the code #912 changes: do #912 first.)

### - [x] 962. Three serde default fns in model.rs all return true (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:41 UTC. `shown` and `def_scale_on` are deleted; their three `#[serde(default = ...)]` attributes name `yes`, the same `-> bool { true }` (src/model.rs). The file format is unchanged (the fn name isn't in it).
- **To verify:** Build, clippy and the full suite pass (`bad_values_from_a_file_are_repaired`, `reopening_loads_takes_racks_and_frozen_tracks`).

`src/model.rs:648 (yes), 1343 (shown), 2537 (def_scale_on); used at 629, 1120, 1123, 2465, 2533`: `yes`, `shown` and `def_scale_on` are the same `-> bool { true }`, used only as #[serde(default = ...)]; the fn name is not part of the file format.

**Fix:** Keep `yes`, delete `shown` and `def_scale_on`, point their attributes at "yes". Covered by bad_values_from_a_file_are_repaired, reopening_loads_takes_racks_and_frozen_tracks and the full suite.

### - [x] 963. Three sfz tests write the same test tone WAV by hand (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:55 UTC, commit `e946aff4` (Cycle 7 duplicate-code and filler check (two read-only checkers))
- **Fixed:** 2026-12-23 10:52 UTC. One test helper `write_tone(path, frames)` in sfz's `mod tests` writes the test tone WAV; the three tests call it with their lengths (480, 4800, 4800) (src/sfz.rs).
- **To verify:** Build, clippy and the full suite pass (`a_root_pushed_past_the_keys_keeps_its_pitch`, `an_instrument_becomes_one_multi_sampler`, `a_region_with_a_huge_offset_and_loop_end_plays_without_overflow`).

`src/sfz.rs:512-517, 534-539, 577-582`: Each builds the same hound WavSpec (1 ch, 48 kHz, 16-bit) and writes `((i*0.05).sin()*8000) as i16`; only the length differs (480/4800/4800). Separate from #905 (the temp folders).

**Fix:** Test helper `fn write_tone(path: &Path, frames: usize)` in sfz's tests. Covered by a_root_pushed_past_the_keys_keeps_its_pitch, an_instrument_becomes_one_multi_sampler, a_region_with_a_huge_offset_and_loop_end_plays_without_overflow.
