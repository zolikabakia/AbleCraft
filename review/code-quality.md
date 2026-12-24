# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(44).md`](../ISSUES(44).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 1017. every_kind_is_made_on_craft_libs checks only one direction, so a kind added to create's match but not to KINDS is never caught, though KINDS' doc says the test keeps the two in step (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:45 UTC. every_kind_is_made_on_craft_libs also walks every device kind fx::all_devices knows and asserts create(kind).is_some() == KINDS.contains(kind), so a kind in create's match but not in KINDS (or the other way) fails; its doc says both directions. Test-only
- **To verify:** craftfx::tests::every_kind_is_made_on_craft_libs passes; with channel_eq dropped from KINDS it fails on the new assertion (the old half alone passed) - tried 2026-12-24; full suite 1137

`src/craftfx.rs:726`: The test loops over KINDS checking create() makes each with its own info id, plus create("chorus") is None. A new arm in create's match (the list fx::create really uses) left out of KINDS passes, and its info().id is never compared to its kind; the doc #1007's fix put on KINDS (craftfx.rs:136-138) claims the test keeps them in step.

**Fix:** Also walk every device kind the fx catalogue knows and assert create(kind).is_some() == KINDS.contains(&kind). Test: a dummy arm in create (or an entry dropped from KINDS) fails the new assertion; the current test still passes.

### - [ ] 1023. Leftovers from #1013's escape_pressed: stray parentheses, a stale doc on craftui::escape, and a test that spells escape_pressed out again (#1013 again) (Low)

- **Status:** Open
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)

`src/dialogs.rs:190`: Old grouping parentheses round one call remain at src/dialogs.rs:190 and src/rackview.rs:350; craftui::escape's doc (src/craftui.rs:50-51) still says the handlers read it as well as egui's key, though they all call escape_pressed; the test at src/app.rs:12173 writes escape_pressed out again.

**Fix:** Drop the parentheses; the test calls escape_pressed for Escape; make `escape` private or fold it into escape_pressed and reword its doc. The build, clippy and the Escape tests pass.

### - [x] 1024. glkeep's new test-only fake module repeats the stand-in helpers glkeep's own tests already have (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:48 UTC. glkeep::fake holds the one set of stand-in helpers - set(egl, glx), now(api), and start / switch_egl / egl / end built on them; glkeep's own tests use fake::set, fake::now and fake::end (their local fake() and now() are gone) and keep fresh() for the counters only. Test-only
- **To verify:** every glkeep test and engine::routing_engine_tests::a_removed_plug_in_closing_its_window_leaves_ablecrafts_context_current pass unchanged (full suite 1137)

`src/glkeep.rs:113`: `fake::start` (src/glkeep.rs:119-124) is the tests' `fresh()` (:486-490) plus `fake(Some(ours), None)` (:475-480); `fake::egl()` (:136-138) is `now(EGL)` (:482-484); `fake::end()` (:141-144) is the `FAKE.with(|f| f.set(None))` ending tests at :516, :539, :557, :583; `switch_egl` (:127-133) is `fake(theirs, None)` read-modify-write.

**Fix:** One set in the `fake` module (`set(egl, glx)`, `now(api)`, start/switch_egl/egl/end on them); `mod tests` uses it and keeps `fresh()` only for the counters. Every glkeep test and the engine's GlKeep test pass unchanged.

### - [x] 1025. Whether a track has clips to render (arrangement or a filled slot) is written out in seven places (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:53 UTC. Track::has_clips() (a clip on the timeline or in a slot) used at all seven places - freeze_track, the arrangement and session freeze menus, command_run's Freeze, menus' freezable check, and missing.rs's tracks_to_freeze_in and unfreezable - each keeping its own is_group / frozen part. No behaviour or text change
- **To verify:** The freeze, portable_tests and menu tests and the full suite pass (1137); no 'arrangement.is_empty() ... slots.iter().any(Option::is_some)' pair left outside has_clips

`src/missing.rs:350`: `!t.arrangement.is_empty() || t.slots.iter().any(Option::is_some)` (or its negation) is at src/missing.rs:334, src/missing.rs:350, src/app.rs:5372-5373, src/arrange.rs:2122, src/session.rs:1759, src/menus.rs:467 and src/command_run.rs:106 - the freeze rules, copied again by hand for the portable export.

**Fix:** `Track::has_clips()` in model.rs used at all seven, keeping the `!t.is_group`/`frozen` parts. The freeze, portable_tests and menu tests pass; no text changes.

### - [x] 1026. The 'empty MIDI track' test for a dropped sample is written out twice in app.rs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:55 UTC. Track::is_empty_midi() (a MIDI track with no devices and no clips, on has_clips) used by the sample-drop accept check and the drop itself. No behaviour change
- **To verify:** The sample-drop tests and the full suite pass (1137); the empty-MIDI condition is written once

`src/app.rs:2960`: `t.kind == TrackKind::Midi && t.devices.is_empty() && t.slots.iter().all(Option::is_none) && t.arrangement.is_empty()` is at src/app.rs:2960 (the drop-accept check) and inside the `empty_midi` closure at src/app.rs:3916 (the drop itself).

**Fix:** One `is_empty_midi(t)` helper (on `has_clips` if added) used at both. The sample-drop tests pass.

### - [x] 1027. The tempo range 20 to 999 BPM is written out as a literal in nine places (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:58 UTC. One model::TEMPO range (20..=999 BPM) used at every tempo clamp and check - als.rs (import, its test), app.rs (tap tempo, the clock follower, the Tempo Follower, whose comment names it), controlbar.rs (typed tempo, nudges), engine.rs (Tempo Follower), mcp.rs (two), model.rs (set_warp_bpm, Song::fix) and netsync.rs: a few more than the nine counted. No behaviour change
- **To verify:** The tempo, als import, clock and tap tests and the full suite pass unchanged (1137); no 20..999 literal left outside model::TEMPO

`src/engine.rs:3980`: `clamp(20.0, 999.0)` or `(20.0..=999.0).contains(..)` on a tempo is at src/als.rs:518, src/als.rs:1213, src/app.rs:2640, src/app.rs:6335, src/app.rs:7532, src/controlbar.rs:254, src/controlbar.rs:443, src/engine.rs:3980 and src/netsync.rs:132 (plus a test at src/als.rs:1482); nothing ties them together.

**Fix:** One `model::TEMPO` range constant used everywhere (app.rs:7532's comment names it). The tempo, als import, clock and tap tests pass unchanged.

### - [ ] 1028. soundcraft-dsp still re-exports Waveform and derives Serialize/Deserialize/Hash on it, though nothing outside the synth uses it (#1008 again) (Low)

- **Status:** Open
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)

`vendor/soundcraft-dsp/src/lib.rs:25`: After #1008 Waveform is used only inside the crate (osc.rs:47-63, plugins/synth.rs:4, 62-67), but `pub use osc::Waveform;` (lib.rs:25) still exports it and its `Hash, serde::Serialize, serde::Deserialize` derives (osc.rs:6) are unused.

**Fix:** Delete the re-export and trim the derive to `Debug, Clone, Copy, PartialEq, Eq`. The builds, soundcraft-dsp's tests and the synth golden runs are unchanged.
