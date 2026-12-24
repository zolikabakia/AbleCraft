# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 1023. Leftovers from #1013's escape_pressed: stray parentheses, a stale doc on craftui::escape, and a test that spells escape_pressed out again (#1013 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 06:37 UTC. The stray grouping parentheses at dialogs.rs (save prompt) and rackview.rs (mapping) are gone; craftui::escape is pub(crate) with its doc saying what it is now - the runtime's Cancel alone, read directly only by the key loop (which reads egui's key events itself, #1022), every other handler calling escape_pressed; the canvas test checks Escape with escape_pressed. Kept rather than folded into escape_pressed because of that one direct reader. No behaviour change
- **To verify:** Build, clippy and the Escape tests (with_the_craft_runtime_the_keys_still_reach_ablecraft, esc_as_the_runtimes_cancel_stops_an_open_and_leaves_hot_swap, the dialog Escape tests) pass; full suite 1139

`src/dialogs.rs:190`: Old grouping parentheses round one call remain at src/dialogs.rs:190 and src/rackview.rs:350; craftui::escape's doc (src/craftui.rs:50-51) still says the handlers read it as well as egui's key, though they all call escape_pressed; the test at src/app.rs:12173 writes escape_pressed out again.

**Fix:** Drop the parentheses; the test calls escape_pressed for Escape; make `escape` private or fold it into escape_pressed and reword its doc. The build, clippy and the Escape tests pass.

### - [x] 1028. soundcraft-dsp still re-exports Waveform and derives Serialize/Deserialize/Hash on it, though nothing outside the synth uses it (#1008 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 06:39 UTC. soundcraft-dsp no longer re-exports Waveform (lib.rs's pub use osc::Waveform is gone: the synth imports it from crate::osc), and its derive is trimmed to Debug, Clone, Copy, PartialEq, Eq (Hash, Serialize and Deserialize had no use). No sound change
- **To verify:** soundcraft-dsp's clippy and tests (31) pass; the golden test passes unchanged (Subtractive Synth bit-identical); full suite 1139

`vendor/soundcraft-dsp/src/lib.rs:25`: After #1008 Waveform is used only inside the crate (osc.rs:47-63, plugins/synth.rs:4, 62-67), but `pub use osc::Waveform;` (lib.rs:25) still exports it and its `Hash, serde::Serialize, serde::Deserialize` derives (osc.rs:6) are unused.

**Fix:** Delete the re-export and trim the derive to `Debug, Clone, Copy, PartialEq, Eq`. The builds, soundcraft-dsp's tests and the synth golden runs are unchanged.
