# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 859. Doc comments sit above the wrong functions (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:46 UTC. Each comment moved to its function: the count-in blink to `beat_blink` (src/session.rs); 'Can item be dropped' to `drop_ok`, 'Deletes the selected notes' to `delete_selected_notes`, 'Renames track' to `name_track_after`, the two `move_track` paragraphs merged into one, and the old `no_clips_here` paragraph (left above `clips_locked` by #815) merged into `no_clips_here`'s (src/app.rs); 'A clip dragged into place' to `land_arr_clip` (src/arrange.rs). Comments only.
- **To verify:** the diff changes only `///` lines; clippy and the full test suite pass.

`src/session.rs:120`: 'Count-in blink...' is on record_into_slot instead of beat_blink (src/session.rs:120); in src/app.rs 'Can item be dropped...' (2825) is on no_clips_here instead of drop_ok, 'Deletes the selected notes...' (3057) on toggle_notes_active, 'Renames track...' and 'Moves a track...' (2772) on move_track; in src/arrange.rs 'A clip dragged into place...' (226) is on arr_group_of instead of land_arr_clip.

**Fix:** Move each comment to its function, or delete the orphans. Check: cargo doc/clippy; no behaviour change.

### - [x] 868. grid_feedback and surface_feedback keep a check that can't fail and repeat the same outputs block (came with #827) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:48 UTC. One helper, `feedback_outs` (src/app.rs): the matching output ports and whether they changed (then the kept names are updated and the caller resets its feedback); `grid_feedback` and `surface_feedback` both use it, and set `remote_out_at` without the check that couldn't fail. Pure cleanup.
- **To verify:** `app::app_tests::feedback_built_before_an_output_is_sent_in_full_once_it_arrives` (#827) and `app::app_tests::surface_lights_never_wait_on_a_full_queue` pass unchanged, with clippy and the full suite.

`src/app.rs:6447`: `if !outs.is_empty() && !msgs.is_empty()` can't be false since both functions return earlier when either is empty (src/app.rs:6447 and 6534); both repeat the same outs/out_names/reset block.

**Fix:** Set `self.remote_out_at = self.ui_now` unconditionally and move the shared outputs-changed check into one helper. Check: the #827 test and the surface/grid feedback tests.

### - [x] 869. run_block_id is a 25-line copy of run_block (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:50 UTC. As the Fix line: `run_block` is now a one-line forwarder to `run_block_id`, its closures leaving out the note id; the copied loop is gone (src/inst.rs). Pure cleanup.
- **To verify:** the golden sound test (every instrument at default and with every control moved) and the inst and duo tests pass unchanged, with clippy and the full suite.

`src/inst.rs:396`: src/inst.rs:365 `run_block` and src/inst.rs:396 `run_block_id` are the same loop (sort events, apply at offsets, render a stereo sample, write io, apply late events, clear); `run_block_id` only also passes the note id. `run_block_id` has one caller (src/inst/duo.rs:374); `run_block` is used at src/inst.rs:494, 694, 807, 951, 1091.

**Fix:** Keep `run_block_id`; make `run_block` a one-line forwarder passing closures that drop the id (monomorphized and inlined: no added branch, allocation or float work). Check: golden sound tests, the inst.rs tests and the duo.rs tests.

### - [x] 870. Four copies of the channel/frame-count helper under three names (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:53 UTC. As the Fix line: `io_size` in src/dsp_common.rs (the shortest-channel body) replaces `chans` (fx2, fx5), `n_frames` (fx3) and `frames_of` (fx4); all 35 callers switched and the four copies deleted. With equal-length channels, as the engine passes, the output is the same.
- **To verify:** the golden sound test and `fx_sweep` `every_new_effect_stays_finite_and_bounded` pass unchanged, with clippy and the full suite.

`src/fx2.rs:26`: `(io.len().min(2), frames clamped)` is written at src/fx2.rs:26 `chans` (9 callers), src/fx5.rs:12 `chans` (5), src/fx3.rs:22 `n_frames` (8) and src/fx4.rs:18 `frames_of` (13). fx3/fx4 clamp to the shortest channel; fx2/fx5 to the first only, so a shorter second channel would index past its end.

**Fix:** Add `pub(crate) fn io_size(io, frames) -> (usize, usize)` (the fx3/fx4 body) to src/dsp_common.rs, switch all 35 callers, delete the four local copies. Equal-length channels (what the engine passes) give identical output. Check: golden tests and fx_sweep every_new_effect_stays_finite_and_bounded.

### - [x] 871. gain_or_off, coef, to_db and bq are copied between the fx files (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:55 UTC. As the Fix line: `gain_or_off`, `coef` (0.01 ms floor; every fx3 caller passes at least 0.01) and `to_db` are in src/dsp_common.rs; the copies in fx2, fx3, fx4 and fx5 are deleted and fx3's two inline dB expressions use `to_db` (same float operations). fx4's and fx2's `bq` left as they are (the optional part).
- **To verify:** the golden sound test (Bus Compressor, Multiband, Transient/Envelope Shaper, Auto Wah among every device) and the fx3/fx5 tests pass unchanged, with clippy and the full suite.

`src/fx3.rs:27`: `gain_or_off` is identical at src/fx2.rs:31 and src/fx3.rs:27. One-pole `coef(ms, sr)` at src/fx3.rs:515 (floor 0.005 ms), src/fx4.rs:23 and src/fx5.rs:17 (floor 0.01 ms); every fx3 caller passes at least 0.01, so all give the same result. `to_db` (src/fx5.rs:21) is written inline at src/fx3.rs:558 and 663. fx4's `bq` (src/fx4.rs:14) is fx3's `bq` (src/fx3.rs:18) with g = 0.

**Fix:** Move `gain_or_off`, `coef` (0.01 floor) and `to_db` into src/dsp_common.rs as pub(crate); delete the copies; use `to_db(lvl)` for the two inline expressions (same float ops). Optionally have fx4's `bq` call fx3's with g = 0. Leave fx2's `bq` (returns a pair, no clamp). Check: golden tests (Bus Compressor, Multiband, Transient/Envelope Shaper, Auto Wah) and the fx3/fx5 tests.

### - [x] 872. Granular repeats its 'no playable sample' early-return block (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:57 UTC. As the Fix line: the two blocks are one private `Granular::pass_events_unplayed(evs)`, called from the no-sample and the unreadable-sample branches, whose why-comments stay at the call sites (src/grain.rs). Pure cleanup.
- **To verify:** `grain::tests` `notes_with_no_sample_end_when_let_go` and `a_short_sample_loses_no_note_off`, and the golden sound test's granular renders, pass unchanged, with clippy and the full suite.

`src/grain.rs:1112`: src/grain.rs:1116-1123 (no sample) and 1134-1141 (sample too short or unreadable) are the same 8 lines: start or stop each queued event, `end_released()`, clear and hand back the events, clear `nexpr` and `view`, return.

**Fix:** A private `fn pass_events_unplayed(&mut self, evs)` holding that body, called from both branches (keep the why-comments at the call sites). Check: grain tests notes_with_no_sample_end_when_let_go and a_short_sample_loses_no_note_off, golden granular renders.

### - [x] 873. Tests hand-roll temp folders instead of test_dir::TestDir (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:01 UTC. As the Fix line: the tests in src/editops.rs (four Consolidate tests), src/model.rs (reload, decode, NaN), src/demo.rs, src/demo_song3.rs (two), src/golden.rs and src/main.rs use `crate::test_dir::TestDir` and its `join`; their own removals are gone. src/codec_tests.rs' `temp` gives a TestDir with the file's path and `done` is gone (five callers). stress.rs's `Folder` left as it is.
- **To verify:** the same tests pass (clippy and the full suite), and after the run no temp-folder entry in the new naming is left by them.

`src/editops.rs:1170`: `TestDir` (#582) removes its folder even when a test fails; these tests build `temp_dir().join(..process::id())` and clean up by hand, leaking the folder on a panic: src/editops.rs:1171, 1265, 1295, 1329; src/model.rs:6090, 6276, 6612; src/demo.rs:478; src/demo_song3.rs:303, 350; src/golden.rs:303; src/main.rs:913; src/codec_tests.rs:10 (its `temp`/`done` re-create TestDir).

**Fix:** Use `crate::test_dir::TestDir::new(..)` and `td.join(..)` in each; delete the manual removals; codec_tests' `temp` returns a TestDir and `done` goes. Leave stress.rs's `Folder` (non-test code). Check: the same tests pass and no ablecraft-* folders are left in the temp folder.

### - [x] 874. Five Consolidate tests repeat the same warped-audio setup (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:04 UTC. As the Fix line: test helpers `warped_audio_app`, `tempo_lane` and `three_late_hits` in the editops test module; the five Consolidate tests and the two Audio Quantize tests use them, keeping their own values and asserts (src/editops.rs). Tests only.
- **To verify:** the seven tests pass (`consolidate_follows_the_tempo_lane`, `consolidate_on_a_tempo_step_renders_at_the_tempo_after_it`, `consolidated_audio_keeps_time_across_a_tempo_change`, `consolidating_under_a_bent_tempo_segment_keeps_its_bend`, `consolidated_warped_audio_stays_warped`, `audio_quantize_pins_hits_to_the_grid`, `audio_quantize_keeps_hand_placed_markers`), with clippy and the full suite.

`src/editops.rs:1264`: src/editops.rs:1170, 1199, 1264, 1294, 1328 repeat the same 10 setup lines (App, tempo 120, audio track, warped AudioRef clip as an ArrClip), four of them also a hand-built tempo lane; the Audio Quantize tests at 1051 and 1351 build the same three-hit clip line for line (1053-1062, 1352-1361).

**Fix:** Test helpers `warped_audio_app(..)`, `tempo_lane(points)` and `three_late_hits()` in the editops test module; switch the seven tests, keeping their own values and asserts. Check: the seven tests pass.

### - [x] 875. Hand-written xorshift loops off the audio thread duplicate dsp_common::Rng (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:07 UTC. As the Fix line: the inline xorshift loops in src/convo.rs (`made_room`), src/demo.rs, src/follow.rs (test), src/golden.rs and src/fx_sweep.rs use `crate::dsp_common::Rng` with the same seeds (`bi()`, or `(next() - 0.5) * k`), the same float operations. The audio-thread copies are left as they are.
- **To verify:** the golden sound test (its input made by `Rng` now) and `fx_sweep`, `convo::a_loaded_response_replaces_the_made_room`, `demo::the_showcase_builds_and_plays` and `follow::it_finds_the_beat_of_a_steady_pulse` pass unchanged, with clippy and the full suite.

`src/golden.rs:27`: The same xorshift32 and scaling as `dsp_common::Rng`, inline with non-zero seeds (bit-identical output): `Rng::bi` at src/convo.rs:466, src/demo.rs:25, src/follow.rs:205 (test); `(Rng::next() - 0.5) * k` at src/golden.rs:27 and src/fx_sweep.rs:21. Audio-thread copies (fx2.rs:36, inst/duo.rs:164, inst.rs:976/1109/1332, grain.rs:537) are left alone on purpose.

**Fix:** Replace each with `let mut r = crate::dsp_common::Rng(<same seed>);` and `r.bi()` or `(r.next() - 0.5) * k`. Check: golden tests compare their input bit for bit; also convo a_loaded_response_replaces_the_made_room, demo the_showcase_builds_and_plays, follow it_finds_the_beat_of_a_steady_pulse.

### - [x] 876. Effect test helpers copied between test modules (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:13 UTC. A test-only `dsp_common::test_util` holds `run_at(p, sr, input)` (blocks of 512), `run_once(p, input)` (one block at 48 kHz), `sine` and `crossings`. fx4's `tests` and `timing_tests` use `run_at` and `sine` (their copies gone); fx3's and fx5's `run` are `run_once`; duo's and cycleblend's `crossings` are the shared one. Tests only (the seven fx4 test modules left as separate modules).
- **To verify:** the same test count passes (1042, as before), with clippy.

`src/fx4.rs:2139`: In fx4, `timing_tests::run(p, sr, input)` (2139) is `tests::run(p, input)` (1810) with a rate argument, and `sine` is identical at 1806 and 2150; `fx3::tests::run` (src/fx3.rs:865) equals `fx5::tests::run` (src/fx5.rs:571); `crossings` is identical at src/inst/duo.rs:515 and src/cycleblend.rs:999. fx4 has seven separate test modules.

**Fix:** One `run(p, sr, input)` and one `sine` in fx4's `mod tests`, used by the other fx4 test modules (optionally merged); one shared `run` and `crossings` for fx3/fx5/duo/cycleblend (e.g. a cfg(test) module in dsp_common). Check: the same test count passes.

### - [x] 877. Instruments' basics! macro re-types plugin_basics (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:16 UTC. As the Fix line: `basics!` in src/inst.rs expands `crate::dsp_common::plugin_basics!($info)` for `info`, `set_param` and `param`, and keeps its own note_on/note_off. Pure cleanup.
- **To verify:** the build, `every_new_instrument_plays_a_note_and_stays_finite`, `controls_are_found_by_id` and the golden sound test pass, with clippy and the full suite.

`src/inst.rs:288`: The first nine lines of `macro_rules! basics` (src/inst.rs:288-298: `info`, `set_param`, `param`) are the whole body of `dsp_common::plugin_basics!` (src/dsp_common.rs:112).

**Fix:** Expand `crate::dsp_common::plugin_basics!($info);` there and keep the note_on/note_off part. Check: build and the inst.rs tests every_new_instrument_plays_a_note_and_stays_finite, controls_are_found_by_id.

### - [x] 878. echo_times only forwards to Echo::times_ms (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:19 UTC. As the Fix line: the body is in the free `echo_times` (now with a doc line), `Echo::times_ms` is gone and `Echo::process` calls `echo_times(&self.p.v, self.tempo)` (src/fx.rs). Pure cleanup.
- **To verify:** `a_long_synced_echo_comes_on_time`, `delays_say_how_long_their_sound_lasts` and the golden Echo render pass unchanged, with clippy and the full suite.

`src/fx.rs:700`: src/fx.rs:700 `echo_times` exists only because `Echo` is private; its one caller is src/devview.rs:478; `Echo::times_ms` (src/fx.rs:688) is also called at src/fx.rs:737.

**Fix:** Move the body into the free `echo_times`, delete the method, call `echo_times(&self.p.v, self.tempo)` at fx.rs:737. Check: fx tests a_long_synced_echo_comes_on_time, delays_say_how_long_their_sound_lasts, the golden Echo render.

### - [x] 879. arr_clip_notes and arr_point_times work out the same loop geometry (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:21 UTC. As the Fix line: `loop_geometry(c)` gives a small `LoopGeometry` (le, st, ls, span, first_end), the same expressions in the same order; `arr_clip_notes`, `arr_point_times` and `midi_range_clip`'s loop-wrap walk (the third copy, from #834) use it (src/editops.rs). Pure cleanup.
- **To verify:** `a_late_piece_of_a_long_loop_keeps_its_notes`, `a_loop_past_the_note_limit_keeps_every_pitch_until_it_ends`, `duplicate_loop_plays_the_new_half_with_its_envelope`, `consolidated_envelopes_are_where_the_clips_play` and `consolidating_the_end_of_a_long_loop_keeps_its_notes` pass unchanged, with clippy and the full suite.

`src/editops.rs:127`: src/editops.rs:73-79 and 128-133 both compute `le`, `st`, `ls`, `span` and `first_end` from the clip and the same 'inside the arrangement clip' test.

**Fix:** One `loop_geometry(c)` (a small struct) used by both, same expressions in the same order. Check: editops tests a_late_piece_of_a_long_loop_keeps_its_notes, a_loop_past_the_note_limit_keeps_every_pitch_until_it_ends, duplicate_loop_plays_the_new_half_with_its_envelope, consolidated_envelopes_are_where_the_clips_play.

### - [x] 880. key_press_value is a test-only forwarder (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:24 UTC. As the Fix line: the doc is on `key_press_value_in` (merged with its own line), `key_press_value` is gone and the test calls `key_press_value_in(.., 0.0, 1.0)` (src/model.rs). Pure cleanup.
- **To verify:** the model key test passes unchanged, with clippy and the full suite.

`src/model.rs:1686`: src/model.rs:1686 `key_press_value(pi, v)` = `key_press_value_in(pi, v, 0.0, 1.0)` is called only from the test at 5543-5550; the app calls `key_press_value_in` (src/app.rs:6169). Its doc comment is the real description.

**Fix:** Move the doc onto `key_press_value_in`, delete `key_press_value`, call `key_press_value_in(.., 0.0, 1.0)` in the test. Check: the model key tests pass.

### - [x] 881. Two MCP tools repeat Track::replace_range by hand (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:27 UTC. As the Fix line: one local `covered(arr, start, end)` gives the replaced and cut counts for the replies, then `Track::replace_range` places the clip, in add_clip's Arrangement branch and set_clip_notes' bars branch (src/mcp.rs). Pure cleanup.
- **To verify:** `set_clip_notes_bars_reach_the_arrangement`, `edits_take_only_what_they_need` and `an_assistant_builds_and_exports_a_song` pass unchanged, with clippy and the full suite.

`src/mcp.rs:465`: add_clip's Arrangement branch (src/mcp.rs:465-473) and set_clip_notes' bars branch (658-667) both split at start and end, drop the clips inside, push and sort, with copied inside/overlaps closures and removed/cut counts; `Track::replace_range` (src/editops.rs:306) does this and is used in 8 places.

**Fix:** One local `covered(arr, start, end) -> (usize, usize)` for the counts (they feed the reply text), then `replace_range(..)` in both branches. Check: mcp tests set_clip_notes_bars_reach_the_arrangement, edits_take_only_what_they_need, an_assistant_builds_and_exports_a_song.

### - [x] 882. Delay Compensation key is unpacked into pdc_compute three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:32 UTC. As the Fix line: `pdc_for_key(song, bp, key)` next to `pdc_compute` unpacks the key, works out the Delay Compensation and gives it the key; `plan_for`, `serve_pdc` and the offline branch use it (the same allocations as before: the key is cloned where it was) (src/engine.rs). Pure cleanup.
- **To verify:** the delay compensation tests and `a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread` pass unchanged, with clippy and the full suite.

`src/engine.rs:3091`: The same slice-the-key, pdc_compute, set p.key lines at src/engine.rs:3090-3092 (plan_for), 3113-3115 (serve_pdc) and 3737-3739 (offline branch); the key layout is repeated at every site. None is real-time.

**Fix:** `fn pdc_for_key(song, bp, key) -> Pdc` next to pdc_key_into, used by all three (no new allocation). Check: the delay compensation tests and a_latency_change_between_syncs_allocates_nothing_on_the_audio_thread.

### - [x] 883. keyed_sidechain and run_keyed copy the same key-lag body; a doc paragraph is on the wrong fn (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:34 UTC. As the Fix line: `#[inline] fn lagged_key(d, k, n)` holds the take/resize/copy/lag body (same fallback, no new allocation); `keyed_sidechain` and `run_keyed` use it and give the buffer back to `d.work`; the stray paragraph is now `run_keyed`'s doc (src/engine.rs). Pure cleanup.
- **To verify:** the sidechain key tests and `playing_asks_for_no_memory` pass unchanged, with clippy and the full suite.

`src/engine.rs:5912`: src/engine.rs:5916-5928 and 5935-5944 do the same take/resize/copy/lag_block/put-back of d.work; keyed_sidechain's first doc paragraph (5906-5907) describes run_keyed, which has none.

**Fix:** `#[inline] fn lagged_key(d, k, n) -> Vec<Vec<f32>>` used by both (same fallback, no new allocation); move the stray paragraph onto run_keyed. Check: the sidechain key tests and playing_asks_for_no_memory.

### - [x] 884. split_pan_mix is used only by its test; the real mixer has its own copy (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:39 UTC. As the Fix line: `split_pan_mix` is deleted (nothing added to the per-sample loop) and `split_pan_places_each_channel_on_its_own` now renders a one-track Set (0.5 left, 0.25 right) through the engine with Split Stereo Pan at (-1, 1), (1, -1) and (-1, -1), and off at pan 0.5, checking the output's left and right (src/engine.rs).
- **To verify:** `engine::split_pan_tests::split_pan_places_each_channel_on_its_own` passes, and fails when the mixer's split-pan formula is changed (tried: (0.75, 0.25) instead of (0.25, 0.5)); clippy and the full suite pass.

`src/engine.rs:4825`: `split_pan_mix` (src/engine.rs:4825-4830) is called only by split_pan_tests (11030-11036); the mixer applies Split Stereo Pan inline (4945-4966), so the test checks a copy, and no test renders with split_pan on.

**Fix:** Delete split_pan_mix (don't put a match in the per-sample loop); rewrite the test to render a one-track Set with split_pan on for (-1,1), (1,-1), (-1,-1) and off at 0.5, checking output L/R. Check: the new test fails if the mixer's split-pan formula is changed.

### - [x] 885. launch_scene and launch_row repeat the per-track queueing loop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:42 UTC. As the Fix line: `Rt::queue_row(tracks, scene, at)` holds the per-track loop; `launch_scene` passes every track and `launch_row` the ones it was given (src/engine.rs). Pure cleanup.
- **To verify:** `a_scene_launch_skips_deactivated_clips`, `a_jump_goes_to_its_rows_clip` and `clip_quantization_overrides_global_and_toggle_cancels_queued_launch` pass unchanged, with clippy and the full suite.

`src/engine.rs:3296`: src/engine.rs:3308-3318 and 3326-3336 differ only in the track filter.

**Fix:** `fn queue_row(tracks, scene, at)` used by both (UI thread). Check: a_scene_launch_skips_deactivated_clips, a_jump_goes_to_its_rows_clip, clip_quantization_overrides_global_and_toggle_cancels_queued_launch.

### - [x] 886. Live gain to dB conversion written out four times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:47 UTC. As the Fix line: `live_gain_db(v)` in src/als.rs, used at the four sites (Volume automation, a track's and Main's volume, a rack chain's volume); 1182 and 998, which differ, left as they are. The optional shared mixer part not done. Pure cleanup.
- **To verify:** `the_main_track_keeps_its_level_and_pan`, `mixer_and_effect_automation_carry_over` and `racks_keep_every_chain` pass unchanged, with clippy and the full suite.

`src/als.rs:613`: `if v <= 0.000_4 { -70.0 } else { (20.0 * v.log10()).clamp(-70.0, 6.0) }` at src/als.rs:43, 613, 721, 801; the track and Main mixer reads (599-617, 707-725) also repeat the Volume/Pan auto_map pushes.

**Fix:** `fn live_gain_db(v)` used at the four sites (leave 1182 and 998, which differ); optionally one fn for the shared mixer part. Check: the als tests (the_main_track_keeps_its_level_and_pan, mixer_and_effect_automation_carry_over, racks_keep_every_chain).

### - [x] 887. Unused functions: Rt::track_rt, Rt::any_session_override, library::load_scala (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:51 UTC. As the Fix line: `Rt::track_rt`, `Rt::any_session_override`, `library::load_scala` and the then test-only `parse_scala` are deleted; `parse_scala_scale` takes the full Scala description, and the scala test checks the same just-intonation and equal-temperament files through it (src/engine.rs, src/library.rs). Nothing that runs changes.
- **To verify:** the build, `library::scala_tests::a_scala_file_reads_as_its_notes_in_cents` and the full suite pass, with clippy.

`src/engine.rs:3185`: No caller in src/, tests/ or benches/ for Rt::track_rt (src/engine.rs:3185-3187), Rt::any_session_override (3378-3380), library::load_scala (src/library.rs:946-949); then parse_scala (890) is used only by its test. The crate-wide allow(dead_code) hides them.

**Fix:** Delete them (and parse_scala with its test asserts unless planned). Check: build and tests.

### - [x] 888. 'Let go of a switched-off MIDI device' dispatch written three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:54 UTC. As the Fix line: one recursive `let_go(dv, evs)` replaces `let_go_rack` and the copied timed/rack branches in the track's MIDI chain, `apply_midi_rack` and `process_rack` (same order, no allocation) (src/engine.rs). Pure cleanup.
- **To verify:** `a_rack_switched_off_lets_go_of_its_latched_notes`, `stop_silences_an_arpeggiator_on_a_track_and_in_a_rack` and `midi_effects_on_busy_chords_ask_for_no_memory` pass unchanged, with clippy and the full suite.

`src/engine.rs:1862`: The same timed/rack let-go branch at src/engine.rs:1865-1869 (inside let_go_rack), 6210-6216 (apply_midi_rack) and 6319-6325 (process_rack).

**Fix:** One recursive `fn let_go(dv, evs)` replacing let_go_rack, used at all three (same order, no allocation). Check: a_rack_switched_off_lets_go_of_its_latched_notes, stop_silences_an_arpeggiator_on_a_track_and_in_a_rack, midi_effects_on_busy_chords_ask_for_no_memory.

### - [x] 889. request_new/request_open/request_quit only forward one call (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 23:57 UTC. As the Fix line: the three sites call `self.request(Pending2::New/Open/Quit)` and the three one-line methods are gone (src/command_run.rs). Pure cleanup.
- **To verify:** `every_ctrl_or_alt_command_runs` and `keys_reach_their_commands` pass unchanged, with clippy and the full suite.

`src/command_run.rs:326`: src/command_run.rs:326-336: three one-line methods, each used once (66, 67, 79), calling self.request(Pending2::New/Open/Quit).

**Fix:** Call `self.request(..)` at the three sites and delete the methods. Check: every_ctrl_or_alt_command_runs, keys_reach_their_commands.

### - [x] 890. MIDI in and out list their ports with the same code (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:00 UTC. As the Fix line: one generic `midi_in::list_ports<T: midir::MidiIO>(io, label)` lists a client's ports with their names (or the label and number); the MIDI input and output both use it (src/midi_in.rs, src/midi_out.rs). Pure cleanup.
- **To verify:** the Windows build and the midi_in/midi_out tests pass with clippy and the full suite; the other three platforms build in CI.

`src/midi_in.rs:31`: src/midi_in.rs:31-37 and src/midi_out.rs:39-45 create the midir client and list ports with names and the same fallback; midir's MidiIO trait covers both.

**Fix:** One generic `list_ports<T: midir::MidiIO>(io, label)` used by both. Check: build on all four platforms (CI) and the midi_in/midi_out tests.

### - [x] 891. Ordering::Relaxed spelled out in full about 35 times in engine.rs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:03 UTC. As the Fix line: `Ordering::Relaxed` is imported at the top of src/engine.rs; the 46 spelled-out `std::sync::atomic::Ordering::Relaxed` are `Relaxed` and the four local imports of it are gone; the other orderings left as they are. Pure cleanup.
- **To verify:** the build, clippy and the full suite pass.

`src/engine.rs:9`: Line 9 imports the atomics but not Ordering; non-test code writes `std::sync::atomic::Ordering::Relaxed` about 35 times and adds local imports at 668, 703, 709, 715.

**Fix:** Import `Ordering::Relaxed` at line 9, use `Relaxed`, delete the four local imports; leave the other orderings. Check: build and clippy.

### - [x] 892. 'track then not_frozen' pair repeated in six MCP tools (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:06 UTC. As the Fix line: `editable_track(a)` beside `track()` gives the track and refuses a frozen one (the same errors, in the same order); the six tools use it, their comments kept, and `not_frozen` (with no caller left) is folded into it (src/mcp.rs). Pure cleanup.
- **To verify:** `a_frozen_track_takes_no_clips_or_notes` and `an_assistant_builds_and_exports_a_song` pass unchanged, with clippy and the full suite.

`src/mcp.rs:381`: `let ti = self.track(a)?; self.not_frozen(ti)?;` at src/mcp.rs:381/384, 397/398, 413/417, 543/544, 562/563, 614/616.

**Fix:** `fn editable_track(a) -> Result<usize, String>` beside track(), used at the six sites (same errors, same order). Check: a_frozen_track_takes_no_clips_or_notes, an_assistant_builds_and_exports_a_song.

### - [x] 893. Crate-wide allow(dead_code) hides 12 functions nothing calls (Low)

- **Status:** Fixed in part (the twelve deleted; the crate-wide allow stays)
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:09 UTC. The twelve are deleted: `widgets::setup_style`, `KNOB`, `SLOT`, `stop_square`, `menus::MENU_TXT`, `controlbar::pos_digits`, `App::held_keys_empty`, `song_scale_label`, `preview_sample`, `commit_groove`, `pr_zoom_at` and `settle_pending` (its doc's point added to `settle_pending_as`'s). Fixed in part: the crate-wide `allow(dead_code)` stays for now - turning it off needs `cargo check` on Linux and macOS to find their cfg-only items, which this Windows run can't do, and a guess would turn CI red.
- **To verify:** the build, clippy and the full suite pass; for the rest, a run that can check Linux and macOS drops the lint and lists what is left.

`src/main.rs:6`: Only definitions found for widgets::setup_style (src/widgets.rs:283-317), widgets::KNOB (193), widgets::SLOT (147), widgets::stop_square (767), menus::MENU_TXT (src/menus.rs:9), controlbar::pos_digits (src/controlbar.rs:1246-1254), App::held_keys_empty (src/app.rs:2317), App::song_scale_label (2466), App::preview_sample (3858), App::commit_groove (5417-5425), App::pr_zoom_at (src/detail.rs:1595) and App::settle_pending (src/app.rs:1797; callers use settle_pending_as).

**Fix:** Delete them (move settle_pending's doc onto settle_pending_as). Drop dead_code from the allow at main.rs:6 locally and run cargo check --all-targets on Windows and Linux to list the rest; delete those too, giving cfg-only items their cfg_attr; then keep the lint on. Check: clippy -D warnings and the tests.

### - [x] 894. Two hand-written 20-field Clip literals repeat Clip::midi (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:13 UTC. As the Fix line: a dropped sample's clip is `Clip { audio, warp: true, warp_bpm, ..Clip::midi(&name, color, beats.max(0.25)) }` (the `let mut clip = clip` rebind gone) and a render's is `Clip { looping: false, ..Clip::midi(&t.name, t.color, beats) }` (src/app.rs). The fields come out the same. Pure cleanup.
- **To verify:** `importing_several_files_keeps_them_all`, `each_freeze_writes_its_own_render`, `a_failed_stem_leaves_the_original_playing` and `slicing_takes_only_the_audio_played` pass unchanged, with clippy and the full suite.

`src/app.rs:3762`: src/app.rs:3762-3780 (a dropped sample) and 5257-5276 (a stem or freeze render) spell out every Clip field, matching Clip::midi (src/model.rs:671-680) except a few; `let mut clip = clip;` (3781) is filler.

**Fix:** `Clip { audio: Some(..), ..Clip::midi(&name, color, beats.max(0.25)) }` and `Clip { looping: false, ..Clip::midi(&t.name, t.color, beats) }`; delete the rebind. Check: importing_several_files_keeps_them_all, each_freeze_writes_its_own_render, a_failed_stem_leaves_the_original_playing, slicing_takes_only_the_audio_played.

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

### - [x] 898. Putting a dropped clip in the arrangement or a slot is written twice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:22 UTC. As the Fix line, with the drop target passed too (the slot comes from it): `App::place_dropped_clip(ti, clip, at, target)` puts the clip in the Arrangement at `at` or in the drop's slot and picks it; the MIDI-clip and sample drops each keep their own rule for when `at` is given (src/app.rs). Pure cleanup.
- **To verify:** `a_dropped_clip_keeps_a_filled_slot_and_the_row`, `new_clips_take_their_place_on_the_lane` and `importing_several_files_keeps_them_all` pass unchanged, with clippy and the full suite.

`src/app.rs:3681`: The same 11-line block at src/app.rs:3681-3692 (MIDI clip) and 3784-3795 (sample).

**Fix:** `fn place_dropped_clip(ti, clip, at: Option<f64>)`; each caller keeps its own rule for when `at` is Some. Check: a_dropped_clip_keeps_a_filled_slot_and_the_row, new_clips_take_their_place_on_the_lane, importing_several_files_keeps_them_all.

### - [x] 899. Transform and Generate run a note tool with the same 8 lines (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:19 UTC. As the Fix line: `App::run_note_tool(nc, tool, vals, changed)` runs a Transform or Generate tool; both panels call it (src/clippanel.rs). Pure cleanup.
- **To verify:** the transform/generator tests in clippanel.rs and transform.rs pass unchanged, with clippy and the full suite.

`src/clippanel.rs:1021`: src/clippanel.rs:1021-1029 and 1161-1169 are identical apart from the key and label.

**Fix:** `fn run_note_tool(nc, tool, vals, changed)` called from both. Check: the transform/generator tests in clippanel.rs.

### - [x] 900. craftui has a private copy of theme::lerp (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-23 00:16 UTC. As the Fix line: `craftui::mix` is deleted and its three calls use `crate::theme::lerp` (src/craftui.rs). The same numbers: the three `t` values (0.55, 0.15, 0.4) are inside 0..1, so `lerp`'s clamp of `t` changes nothing, and a mix of two colours never leaves 0..255, so `mix`'s clamp didn't either.
- **To verify:** `the_craft_theme_is_not_rebuilt_every_frame` and the full suite pass, with clippy; `craft_theme_json()` comes out byte for byte as before for every theme (by the reasoning above; a reviewer can compare it).

`src/craftui.rs:67`: craftui::mix (src/craftui.rs:67-70) equals theme::lerp (src/theme.rs:108-112) for the three calls (82, 93, 101). widgets::mix truncates and differs; leave it.

**Fix:** Delete craftui::mix and call theme::lerp. Check: craft_theme_json() output byte-identical for every theme; the_craft_theme_is_not_rebuilt_every_frame.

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
