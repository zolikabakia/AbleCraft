# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(66).md`](../ISSUES(66).md).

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

### - [ ] 906. Six more inline xorshift32 copies beside `dsp_common::Rng` (Low)

- **Status:** Open
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))

`src/app.rs:9249, 9461 (tests); src/convert.rs:316; src/fft.rs:107; src/stems.rs:209, 259`: #875 moved its listed sites onto `dsp_common::Rng`; these six are the same shift-13/17/5 loop written out again.

**Fix:** Use `crate::dsp_common::Rng` with the same nonzero seeds (`next()` is bit-identical for a nonzero seed). Sound-affecting sites (convert dither, stems) must render bit-identically: the golden tests and the codec tests cover them.

### - [ ] 907. Leftovers of #870 and #891: convo sizes by the first channel inline; five local imports still name `Relaxed` (Low)

- **Status:** Open
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))

`src/convo.rs:551; src/engine.rs:809, 840, 855, 3589, 6722`: `convo.rs:551` works out the block size from the first channel by hand where the other effect files now call `dsp_common::io_size`. In engine.rs `Relaxed` is now imported at the top (#891), but five local `use` lines still list it beside `Acquire`/`Release`.

**Fix:** Call `io_size` in convo (same result for the equal-length channels the engine passes); drop `Relaxed` from the five local imports. The full suite and the golden tests cover both.
