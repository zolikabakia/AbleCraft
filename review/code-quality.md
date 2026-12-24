# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(50).md`](../ISSUES(50).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 1004. CraftFx writes out the same 'main effect, then the second effect' iterator three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:42 UTC. One private CraftFx::effects_mut() (the main craft effect, then the second) used by prepare (with self.offline copied to a local first), set_offline and reset. latency() keeps its own sum: it reads the two without &mut. No behaviour change
- **To verify:** craftfx's tests and the golden sound test pass unchanged (full suite 1130); no 'self.fx.iter_mut().chain' left outside effects_mut

`src/craftfx.rs:221`: `self.fx.iter_mut().chain(self.then.iter_mut().filter_map(|t| t.fx.as_mut()))` appears in `prepare` (src/craftfx.rs:221), `set_offline` (:265) and `reset` (:274); `latency()` (:368) adds up the same pair by hand.

**Fix:** One private `effects_mut(&mut self)` iterator used at all three places (copy `self.offline` to a local first in `prepare`). Nothing changes: craftfx's tests and the golden sound tests pass unchanged.

### - [x] 1005. Channel EQ's Low Cut high-pass is designed twice, and the first design (at 48 kHz) is always thrown away (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:44 UTC. CraftFx::low_cut stores Biquad::default() (nothing runs before prepare: process returns until the effect is made); the one design is LowCut::design(sample_rate), called in prepare. No behaviour change
- **To verify:** the_channel_eq_boosts_its_mid_and_cuts_its_lows and the golden test pass (full suite 1130); one Biquad::design(HighPass ...) left in craftfx.rs

`src/craftfx.rs:99`: `CraftFx::low_cut` (src/craftfx.rs:99) and `prepare` (:231) both call the same `Biquad::design(FilterType::HighPass, hz, FRAC_1_SQRT_2, 0.0, sr)`; the builder's copy uses a fixed 48 kHz, and `prepare` always replaces it before `process` runs, so it is never used.

**Fix:** Store `Biquad::default()` in `low_cut()` and keep the one design in `prepare` (or a small `LowCut::design(sr)`). Nothing changes: `the_channel_eq_boosts_its_mid_and_cuts_its_lows` and the golden tests pass.

### - [x] 1006. The 'invert all channels' map is written out twice in craftfx.rs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:47 UTC. One fn invert_all (craft-libs' invert, Channels set to All) beside same_ids, used by invert() and by trim()'s second effect. No behaviour change
- **To verify:** the Trim and Invert tests (the_trim_sets_its_level_and_phase, trims_invert_switched_back_mid_fade_turns_round_smoothly, every_kind_is_made_on_craft_libs) and the golden test pass (full suite 1130)

`src/craftfx.rs:465`: `invert()` (src/craftfx.rs:465-467) and the second effect of `trim()` (:499-501) have the same closure setting craft-libs' invert `channels` to 0 (All).

**Fix:** One `fn invert_all(_: &Params, fx: &mut dyn AudioEffect)` beside `same_ids`, used in both. Nothing changes: the Trim/Invert tests and golden runs pass.

### - [x] 1007. KINDS' doc calls it 'the one list' though it is test-only and create's match is the real list (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:50 UTC. KINDS' doc now says it is the tests' copy of the kinds create makes (create's match is the list the program uses; every_kind_is_made_on_craft_libs keeps them in step), and fx.rs's comment points at craftfx's create instead of 'its one list'. Comments only
- **To verify:** Build, clippy and the full suite pass (1130); the comments read as described

`src/craftfx.rs:123`: The doc on `KINDS` (src/craftfx.rs:123-126) says 'the one list', but `KINDS` is `#[cfg(test)]` and the list the program uses is `create`'s match (:129-146); fx.rs:1433 also calls craftfx.rs 'its one list'.

**Fix:** Reword: KINDS is the test's copy of the kinds `create` matches, kept in step by `every_kind_is_made_on_craft_libs`; drop 'its one list' at fx.rs:1433. Comments only.

### - [x] 1008. soundcraft-dsp's noise waveforms, Waveform::ALL/from_index and PinkNoise have had no caller since the Signal Generator moved to craft-libs (#983) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:54 UTC. Deleted from vendor/soundcraft-dsp: the WhiteNoise and PinkNoise waveforms with their Osc::next arms, Waveform::ALL and from_index, util::PinkNoise, and Osc's rng/pink fields - and with them the seeds that only fed that noise (Osc::new and the synth's Voice::new take none; every voice starts the same, as it already sounded). osc.rs's doc names the synth only. No sound change
- **To verify:** soundcraft-dsp's tests (31) and the golden test pass unchanged - Subtractive Synth bit-identical (full suite 1130)

`vendor/soundcraft-dsp/src/osc.rs:19`: `Waveform::ALL`/`from_index` (osc.rs:19-24) served only the old Signal Generator; the synth's `wave()` (plugins/synth.rs:62-67) picks Square, Sine, Triangle or Saw. So the WhiteNoise/PinkNoise variants and their `Osc::next` arms (osc.rs:79-83), `Osc`'s `pink` field and `util::PinkNoise` (util.rs:201-224) are unreachable, kept only by the `pub use` (lib.rs:25); osc.rs:1's doc is stale.

**Fix:** Delete them and fix the doc. The synth never picks a noise wave, so the golden runs (Subtractive Synth) stay bit-identical.

### - [x] 1009. soundcraft_dsp::midi_to_hz has no caller (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:56 UTC. soundcraft_dsp::midi_to_hz, called nowhere in src/, vendor/soundcraft-dsp, tests/ or tools/, is deleted
- **To verify:** Build, clippy (also -p soundcraft-dsp) and the full suite pass (1130); no midi_to_hz left

`vendor/soundcraft-dsp/src/lib.rs:416`: `pub fn midi_to_hz` (vendor/soundcraft-dsp/src/lib.rs:415-418) is called nowhere in src/, vendor/soundcraft-dsp, tests/ or tools/ (as #988's is_generator was).

**Fix:** Delete it; the build and tests pass.

### - [x] 1010. model::has_hosted repeats missing::uses_plugins word for word, and the portable export picks its unfreezable tracks in two copies (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:58 UTC. model::has_hosted is song.all_tracks().any(|t| missing::uses_plugins(&t.devices)) - the same recursion, written once; the portable export's two copies of its unfreezable-track selection became one missing::unfreezable iterator with #1001 (b9ef4e6e), used by chains_not_portable and plugins_left_live. No behaviour or text change
- **To verify:** missing::portable_tests and the MCP plug-in tests pass (full suite 1130); has_hosted has no walk of its own

`src/model.rs:3833`: `has_hosted`'s inner `any` (src/model.rs:3833-3838) is the same recursion as `missing::uses_plugins` (missing.rs:298-300); `chains_not_portable` (missing.rs:350-353) and `plugins_left_live` (missing.rs:359-380) build the same groups+returns+Main selection and each walks the device tree for plug-ins again.

**Fix:** `has_hosted` as `song.all_tracks().any(|t| missing::uses_plugins(&t.devices))`; one `unfreezable(song)` iterator for both missing.rs functions. User text unchanged; `portable_tests` and the MCP plug-in check pass.

### - [x] 1011. A portable-export test renames plug_named to plug with a local alias (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:50 UTC. The plug alias in a_portable_export_asks_first_naming_the_plug_ins_that_stay_live is gone; its three calls use plug_named as the other test does. Test-only
- **To verify:** missing::portable_tests pass (full suite 1130); no 'let plug = plug_named' left

`src/missing.rs:646`: `a_portable_export_asks_first_naming_the_plug_ins_that_stay_live` starts with `let plug = plug_named;` (src/missing.rs:646) and calls `plug(...)` three times; the other test calls `plug_named` directly.

**Fix:** Delete the alias; the test passes.

### - [x] 1012. knob_at's doc still points at the knob function, which was deleted (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:50 UTC. knob_at's doc describes knob_at itself: a rotary knob at rect on a 0..1 travel, drag up or down, double-click resets to default, named for screen readers (it pointed at the deleted widgets::knob). Comment only
- **To verify:** Build, clippy and the full suite pass (1130); knob_at's doc no longer names knob

`src/widgets.rs:317`: `knob_at`'s doc (src/widgets.rs:317) reads '`knob` at `rect`, named `name`', but `widgets::knob` was removed.

**Fix:** Describe `knob_at` itself (a rotary knob on a 0..1 travel, drag up/down, double-click resets, named for screen readers). Comment only.

### - [x] 1013. 'Escape was pressed' is written out as egui's key plus craftui::escape eight times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 04:01 UTC. One craftui::escape_pressed(ctx) (egui's Escape key or the runtime's Cancel) used at the eight places that wrote both out: dialogs.rs (six), arrange.rs's pan menu, rackview.rs's mapping. Same check, same order. No behaviour change
- **To verify:** The dialog and menu Escape tests and the full suite pass (1130); no 'key_pressed(Key::Escape)) || crate::craftui::escape' left

`src/dialogs.rs:157`: `ctx.input(|i| i.key_pressed(Key::Escape)) || crate::craftui::escape(ctx)` appears at src/dialogs.rs:157, 190, 235, 919, 1025, 1175, src/arrange.rs:3078 and src/rackview.rs:350; craftui::escape's doc says every Escape handler must read both, so one left out would miss a Cancel.

**Fix:** One `craftui::escape_pressed(ctx)` used at the eight places. The dialog Escape tests pass.

### - [x] 1014. The arrangement's lane-height drag and reset is written twice, with its 20-300 range as bare numbers three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 04:03 UTC. One LANE_H range constant (20..=300 points) used by the lane edge, the header's grey area and Fit; one App::drag_lane_height(resp, uid, from) for the two drags (the header keeps its r.height() + 1.0; its click still picks the track only when it wasn't a double-click). No behaviour change
- **To verify:** The lane-height tests and the full suite pass (1130); no clamp(20.0, 300.0) left in arrange.rs

`src/arrange.rs:1812`: The lane's bottom edge (src/arrange.rs:1812-1818) and the track header's grey area (:2583-2589) both clamp `height + drag_delta().y` to 20..300 and remove `lane_h[uid]` on double-click; the range appears a third time in fit-heights (:1503).

**Fix:** One `LANE_H` range constant and one `drag_lane_height` helper (keeping the header's `r.height() + 1.0`). The lane-height tests pass.

### - [x] 1015. glkeep's real-GL test module declares dlopen and dlsym again (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 04:19 UTC. real_gl_tests no longer declares dlopen/dlsym itself: the Linux sys module's two are pub(super) and the test module uses them. Test-only
- **To verify:** Built and run on Linux (WSL Fedora, 2026-12-24): no warnings, the 9 glkeep tests pass including both real_gl_tests (software GL); the CI 'Real OpenGL keep' step passes; Windows full suite 1130

`src/glkeep.rs:568`: `real_gl_tests` (src/glkeep.rs:568-571) declares its own extern `dlopen`/`dlsym`, which the Linux `sys` module (:219-222) already declares under the same cfg.

**Fix:** Make `sys`'s two `pub(super)` and use them in `real_gl_tests`. Test-only; the Linux CI real-GL step passes.
