# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(48).md`](../ISSUES(48).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 896. Drag pixels to whole steps with a stored remainder is written 4 times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-24 00:08 UTC. One widgets::drag_step_count(ui, resp, key, dy, px) adds a drag's move up under its key, hands back the whole steps and keeps the rest, letting it go when the drag stops; the control bar's drag_steps, the clip panel's drag_field and pitch box and the envelope's own length use it with their own step sizes and moves (the endless, speed-curved drag where they had it, the plain one elsewhere). The clip panel field and the envelope length no longer carry a drag's leftover pixels into the next drag, as the control bar and the pitch box already did
- **To verify:** widgets::drag_step_tests::a_new_drag_starts_from_no_leftover (2.5 steps then, after letting go, 0.6: 2 then 0; with the leftover kept it gives 1); the control bar's tests and the full suite pass (1117)
- **Note:** 2026-12-23 00:20 UTC (Fix run 7). Skipped as not a pure cleanup: the clip panel's drag fields and the envelope length keep a drag's leftover pixels for the next drag, and the shared helper would clear them when a drag stops, as the control bar does - a change in how those fields respond. For the person to decide, or a fix run that may change behaviour.

`src/controlbar.rs:56`: controlbar drag_steps (src/controlbar.rs:62-72, cleared on drag stop), clippanel drag_field (src/clippanel.rs:72-79, never cleared), clippanel pitch box (830-845), detail envelope length (src/detail.rs:1224-1233, never cleared).

**Fix:** One `widgets::drag_step_count(ui, resp, key, dy, px) -> i32` that clears on drag stop, used by all four (the two that never cleared now match the control bar's documented behaviour). Test: drag 2.5 steps, let go, drag 0.6: 2 then 0. Check: the control bar target test.

### - [x] 897. The chooser chevron is drawn by the same polyline in 5 places (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `53102911`): `chooser_arrow` (src/controlbar.rs:101-103) is still a one-line wrapper that only forwards to `widgets::chevron`, used at 362, 536, 595, 643, 650, 904: call `widgets::chevron` there and delete it.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 19:37 UTC. One `widgets::chevron(painter, c, col, width)` draws the chooser chevron; the control bar's `chooser_arrow`, the two in the clip panel, the session one and the detail one (keeping its 1.3 width) call it - the same polyline, so the look is unchanged. The rest, 2026-12-23 23:51 UTC: The control bar's chooser_arrow wrapper is deleted; its six places (browser menu, metronome menu, quantize, key, scale, CPU menu) call widgets::chevron(.., 1.4) - the same width, so the same look
- **To verify:** Build, clippy and the full suite pass (1116); no chooser_arrow left in src; --screenshot captures of the control bar unchanged

`src/controlbar.rs:102`: src/controlbar.rs:103 (chooser_arrow, used 6 times), src/clippanel.rs:100 and 1262, src/session.rs:2014, src/detail.rs:1138 (width 1.3; others 1.4).

**Fix:** Move it to `widgets::chevron(painter, c, col, width)` and use it everywhere (detail keeps 1.3). Check: --screenshot captures unchanged.

### - [x] 901. Workflow repeats the build-error step 3 times and the apt list twice, with dead matrix.arch terms (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `53102911`): the same apt-get list is still written out twice in .github/workflows/review.yml:43-47 and :123-127: use `sh tools/install-linux-deps.sh` there too.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 20:20 UTC. 2026-12-23: the build-error step is one script (tools/show-build-errors.sh, each system passing its own error words), the apt list one script (tools/install-linux-deps.sh), and the dead matrix.arch terms are gone from the Linux and Windows concurrency groups The rest, 2026-12-23 23:58 UTC: review.yml's two Linux library steps (the review and tests jobs) run sh tools/install-linux-deps.sh - the same package list - instead of writing it out; the script's comment names both workflows
- **To verify:** packaging_tests::no_plain_workflow_value_holds_a_colon_and_space passes; the next Review run's Linux jobs install the libraries and pass; no apt-get list left in .github/workflows/
- **Fixed:** 2026-12-23 20:55 UTC. 2026-12-23: the build-error step is one script (tools/show-build-errors.sh, each system passing its own error words), the apt list one script (tools/install-linux-deps.sh), and the dead matrix.arch terms are gone from the Linux and Windows concurrency groups. 2026-12-23 21:20 UTC: the macOS and Linux run lines are quoted - unquoted, their 'ld: ...' words made GitHub refuse the whole workflow (every push from a8ab4a5b to 3fa63aae built nothing); new test packaging_tests::no_plain_workflow_value_holds_a_colon_and_space fails on that file The rest, 2026-12-23 23:58 UTC: review.yml's two Linux library steps (the review and tests jobs) run sh tools/install-linux-deps.sh - the same package list - instead of writing it out; the script's comment names both workflows
- **To verify:** packaging_tests::no_plain_workflow_value_holds_a_colon_and_space passes; the next Review run's Linux jobs install the libraries and pass; no apt-get list left in .github/workflows/

`.github/workflows/build.yml:47`: 'Show the build errors' at build.yml:47-53, 94-100, 140-147 differs only in grep words; the apt-get list is at 78-83 and 176-182; the linux and windows concurrency groups (64, 114) contain a matrix.arch term that is always empty.

**Fix:** tools/show-build-errors.sh (extra pattern as $1) and tools/install-linux-deps.sh called from the steps; drop the matrix.arch term. Check: same job names and groups, all four platforms green.

### - [x] 903. Forwarding-only wrappers and local aliases in widgets.rs (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `53102911`): `let to_t = meter_t;` (src/session.rs:1576) is the same rename-only alias, left in the track fader's dB scale code.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 19:40 UTC. One `widgets::fader` with the `rms` parameter (the plain callers pass None; `fader_levels` became it); `text_on` is gone, its callers use `theme::on_fill` as 21 places already did; the local `to_t`/`from_t` aliases are gone (src/widgets.rs and its callers). The look is unchanged. The rest, 2026-12-23 23:53 UTC: The rename-only alias let to_t = meter_t; in the session strip's fader scale (src/session.rs) is gone; the scale calls meter_t itself
- **To verify:** Build, clippy and the full suite pass (1116); no to_t alias left in src/session.rs

`src/widgets.rs:674`: widgets::fader (src/widgets.rs:674-676) only calls fader_levels(.., None) (callers session.rs:762 and a test); text_on (219-221) only returns theme::on_fill(bg) (27 callers, while 21 places call on_fill directly); `let to_t = meter_t; let from_t = meter_db;` (682-683) only rename.

**Fix:** One `fader` with the rms parameter; drop the aliases; replace text_on with theme::on_fill and delete it. Check: a_fader_with_no_travel_stays_put, every_button_label_reads_in_every_theme, full cargo test.

### - [x] 905. About 50 tests still build temp folders by hand instead of `TestDir` (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `53102911`): tests still build `temp_dir().join(..process::id())` and remove it by hand: src/als.rs:1393, src/browser.rs:2869, src/files.rs:106-107, src/prefs.rs:556, src/single.rs:939, 950, 996 (single files: src/midifile.rs:121, src/files.rs:93): move them onto `TestDir`.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 01:25 UTC, commit `534684f6` (Validation of fix run 7 (CI run and read-only cleanup check))
- **Fixed:** 2026-12-23 20:36 UTC. 2026-12-23: the tests in app.rs (17 and temp_wavs), engine.rs (8 and the export temp helper), library.rs (6), mcp.rs (6), sfz.rs (3), plugins.rs (3) and codec_tests.rs (1) take their folder from crate::test_dir::TestDir; their own create and remove lines are gone, every assertion unchanged (App::for_tests' screenshot path and the drop test's never-made file stay as they are: no folder is made) The rest, 2026-12-24 00:02 UTC: The tests named in the validation take their folder from TestDir: als only_presets_are_read_for_their_kind, browser my_tags_show_with_extensions_hidden_or_shown, files text_past_the_limit_is_refused and a_link_inside_the_folder_is_refused (the link itself still removed first), prefs unsaved_work_is_offered_only_when_its_run_is_gone, single each_home_gets_its_own_secret, a_damaged_key_is_replaced_and_kept, the_key_is_kept_without_hard_links, midifile's export round trip; their own create and remove lines are gone, every assertion unchanged
- **To verify:** The full suite passes (1116); no temp_dir().join(format!("ablecraft-...", process::id())) left in src/ outside test_dir.rs (single.rs's message-only Set paths are never created)

`src/app.rs:8722, 9153, 9347, 9416, 9494, 9685, 10150; src/engine.rs:10138-10263, 12402; src/library.rs:192, 730, 781, 1802; src/mcp.rs:776-1045; src/sfz.rs:510, 531, 609; src/plugins.rs:1100-1142; src/codec_tests.rs:133`: #873 moved the tests it listed onto `crate::test_dir::TestDir`, but these still build `temp_dir().join(..process::id())` and remove it by hand (or not at all), the same pattern #873 removed: duplicate setup, and a failed assertion leaves the folder behind.

**Fix:** Use `TestDir` (bind it for the test's life, `let (_dir, p) = ...` where a path is needed). Tests only; every assertion unchanged; the full suite covers it.

### - [x] 989. docs/AUDIO-MATHS.md contradicts itself and the code in three places since the CraftLibs move (Low)
- **Status:** Fixed in part (validation 2026-12-23, separate reviewer, at `53102911`): docs/AUDIO-MATHS.md:53 puts craft-libs' `design::design` in the Before column and 'the same coefficients within 2e-6' in Now (Before should be SoundCraft's own, Now `design::design`); :12 still says devices.json was recorded 'before anything moved'; :56 still calls both designs bit-identical, untrue for the first-order row.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:50 UTC, commit `d934abc2` (Cycle 8 duplicate/filler check and the effects-vs-CraftLibs comparison (read-only))
- **Fixed:** 2026-12-23 19:23 UTC. docs/AUDIO-MATHS.md agrees with itself and the code: the first table is headed as the result of the FFT and filter-design move (2026-11-29), pointing to the later sections; the first-order row names craft-libs' `design::design` (Butterworth order 1, the same coefficients within 2e-6); the parenthesis about files still on disk is gone (they are). Doc only. The rest, 2026-12-23 23:58 UTC: docs/AUDIO-MATHS.md: the golden recording is said to be first made before anything moved, with the runs of devices whose sound changed with their move recorded again (line 12); the first-order row has SoundCraft's own formula as Before and design::design as Now (53); 'bit-identical' is said of the second-order designs only, the first-order ones within 2e-6 (56)
- **To verify:** Read docs/AUDIO-MATHS.md lines 9-16, 52-62 against src/golden.rs and fx3::craft_biquad_tests::first_order_sections_keep_their_coefficients: no contradiction left

`docs/AUDIO-MATHS.md:51, 17-24, 172-175`: (1) Row 51 says the first-order sections are SoundCraft's own (craft-libs has none); since 6f9ef121 they come from craft_audio_dsp::design, as the same file's helpers table says. (2) 'Result after the move: every other device 0 (bit for bit)' is out of date (Pedal 1.2e-4 from the biquad-state move; ten devices re-recorded). (3) 'The files are still on disk... can be deleted by hand': meter.rs, spectrum.rs, pitch_detect.rs, pan.rs, offline.rs are gone.

**Fix:** Doc only: row 51 -> craft-libs' design::design, Butterworth order 1 (same coefficients within 2e-6, 2026-12-23); head the first table 'Result after the FFT and filter-design move (2026-11-29)' with a pointer to the later sections; delete the parenthesis.

### - [x] 995. chevron's doc comment now sits on drag_or_reset, and chevron has none (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 22:05 UTC, commit `53102911` (Fix run 9 validation (separate reviewers))
- **Fixed:** 2026-12-23 23:55 UTC. chevron's doc line is back above widgets::chevron; drag_or_reset keeps only its own doc (and the doubled blank line before it is one)
- **To verify:** Build, clippy and the full suite pass (1116); src/widgets.rs: the chevron line sits on pub fn chevron, drag_or_reset's doc starts with 'A value field's drag'

`src/widgets.rs:789-804`: d78b16af (#895) put `drag_or_reset` between chevron's `/// A chooser's down chevron...` line and `pub fn chevron`: drag_or_reset's doc opens with the chevron sentence and chevron is undocumented. No change in behaviour.

**Fix:** Move that doc line down to sit just above `pub fn chevron`.
