# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

### - [x] 1209. A doc line about Audio Quantize sits on another test (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 16:37 UTC, commit `6a67209f` (Validation of cycle 14)
- **Fixed:** 2026-12-30 22:20 UTC. Moved back above its own test
- **To verify:** comment only: `audio_quantize_keeps_hand_placed_markers` (editops.rs) has its line again

`src/editops.rs:1531`: The doc line 'Audio Quantize keeps hand-placed warp markers and pins the hits between them (#266).' sits on the new test `slices_and_quantize_follow_what_the_clip_plays`; it belongs to `audio_quantize_keeps_hand_placed_markers` (line 1620), which has none now. Example: Comment only (the same kind as #1204).

**Fix:** Move it.

### - [x] 1311. The choice of what a MIDI effect does to the block's notes is written out three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. One `run_midi_fx` for the track, a rack of MIDI effects and a rack's chain; MPE Control works on the messages after it
- **To verify:** `racks_of_midi_effects_end_notes_and_send_controls` (engine.rs; it fails with CC Control's or the Monitor's line taken out of `run_midi_fx`), the other tests on MIDI effects, and the golden sounds, unchanged

`src/engine.rs:6689`: The chain midi_cc -> cc_control_msgs, midi_monitor -> monitor_notes, midi_fx_timed -> midi_fx_timed_apply, else midi_fx_apply when there are notes is in the track loop (engine.rs:4601-4619), apply_midi_rack (6566-6574) and process_rack (6689-6699); #1066 added the CC and Monitor branches to the two rack copies. Example: A new MIDI effect or a fix must be made in three places; #1066 was exactly this, CC Control and MIDI Monitor doing nothing inside racks because only the track's copy knew them.

**Fix:** One function run_midi_fx(d, evs, cc, song, sr, frame0, n) called from all three; midi_mpe does nothing in it (midi_fx_apply already ignores that kind), and process_rack calls mpe_control(dv, &mut cctl) after it.

### - [x] 1312. The new Device::each_deep repeats the walk through rack chains and kit returns that five nested functions in the same file still write by hand (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. All of them, and the same walk in the check of a Set's settings, the opening of a Set and the list of its sounds, go through `each_device`, which is `Device::each_deep` for a list
- **To verify:** the tests on racks' copies, sidechains, modulators and the check of a Set still pass (model.rs)

`src/model.rs:1594`: They are walk in renew_device_ids (model.rs:2916), keys in insert_track_block (3001), devices in fix (3338), retarget_mods (4075) and targets in forget_devices (4128); each only does something to every device and then recurses over chains and kit_returns. Example: Five hand-written recursions to keep in step when a device gets another place that holds devices; one that is missed leaves old ids or sidechains there.

**Fix:** Replace each with `for d in ds { d.each_deep(&mut |d| ...) }`, keeping its body and dropping its recursion; the order (device first, then its chains) is the same.

### - [x] 1313. The new Track::each_clip_mut writes out once more the list of a track's clips that seven other places spell out as one long iterator chain (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. `Track::clips_mut`, used in the seven places and by `each_clip_mut`
- **To verify:** the tests on take lanes, copies and frozen tracks still pass (model.rs, app.rs)

`src/model.rs:3989`: `slots.iter_mut().flatten().chain(arrangement ...).chain(takes ...)` is at model.rs:3315, 3439, 3790, 4004, 4093, 4107 and app.rs:8299. Those leave out the frozen original or visit it themselves, so each_clip_mut can't simply replace them. Example: The same 200-character expression eight times; a new place for clips on a track has to be added to all of them.

**Fix:** Add Track::clips_mut(&mut self) -> impl Iterator<Item = &mut Clip> without the frozen track (as the new TimeChunk::clips_mut does for a time chunk), use it in the seven places, and make each_clip_mut that loop plus its frozen recursion.

### - [x] 1314. Six tests cut one routine out of the Windows setup script with the same split expression (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:14 UTC. `routine(iss, head)` in the packaging tests, used in all six places and by the new setup tests
- **To verify:** the packaging tests pass (main.rs)

`src/main.rs:756`: `iss.split("function X").nth(1).and_then(|s| s.split("\nend;").next()).expect(..)` is at main.rs:756, 782, 784, 900, 913 and 914; four of them came with this fix run. Example: Six long copies of one parsing rule in the setup tests; a change in how the script ends its routines means six edits.

**Fix:** A test helper `fn routine<'a>(iss: &'a str, head: &str) -> &'a str` that panics naming the missing routine, called in all six.

### - [x] 1315. click_track_menu builds its own headless window, text search and mouse click although testui::Harness already does all three (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. The shared harness does it
- **To verify:** the tests that use `click_track_menu` still pass (app.rs)

`src/app.rs:13905`: Its 20 lines of context, shape search and move/press/release frames (app.rs:13906-13926) repeat Harness::frame and Harness::click_label (testui.rs:30 and 104); session.rs:2793 already clicks this same menu's Delete with click_label. Example: A second, weaker test harness to maintain beside the shared one (it finds only top-level text shapes and doesn't install the craft-ui runtime).

**Fix:** `let mut h = Harness::new(400.0, 1200.0); let mut view = |ui: &mut egui::Ui| app.track_menu(ui, TrackRef::Track(1), false); h.frame(vec![], &mut view); assert!(h.click_label(row, &mut view));` and keep the loop that runs app.later.

### - [x] 1316. The new clip editor tests write the move, press and release frames of a click by hand three times (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. One `click` for the module, drawing as `frame` does
- **To verify:** the clip panel's tests still pass (`editor_use_tests`, detail.rs)

`src/detail.rs:3978`: The triple is at detail.rs:3978-3980 and 3991-3993 and in the click closure of only_a_click_in_the_grid_goes_to_the_other_clip, and Harness::click (testui.rs:94) sends the same frames. Example: About ten extra lines of event plumbing, and three copies to change if the harness's way of clicking changes.

**Fix:** One module helper click(app, h, at) that calls h.click(at, false, ..) with the same drawing closure as frame(), used in all three places; button() stays for the drag tests.

### - [x] 1317. Tests spell out a whole tempo lane point by point although editops' tests already have a tempo_lane helper (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. `model::tempo_lane`, for tests only, used in all of them
- **To verify:** the tests on tempo lanes still pass (engine.rs, app.rs, mcp.rs, model.rs, editops.rs)

`src/engine.rs:11097`: The new ones are engine.rs:11097, app.rs:9070 and 9274, mcp.rs:1116 and model.rs:4808; older ones are engine.rs:9049, 13026 and 13669, mcp.rs:919 and even editops.rs:1462, in the same module as the helper (editops.rs:1161). Example: Ten long AutoLane/AutoPoint literals of up to three points each hide the few numbers a test is about.

**Fix:** Move tempo_lane(&[(beat, bpm, curve)]) to a crate-wide #[cfg(test)] place and use it in these tests, which also removes their local `n` and `p` closures.

### - [x] 1318. Three new tests look a device's control up by hand instead of calling Device::get (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. All three use `Device::get`
- **To verify:** the three tests still pass (sfz.rs, sf2.rs, library.rs)

`src/sfz.rs:703`: `d.params[d.info().unwrap().params.iter().position(|p| p.id == id).unwrap()]` is at sfz.rs:703, sf2.rs:183 and library.rs:1854, and Device::get(id) (model.rs:1587) returns that value. Example: Three copies of a lookup that has a method, each harder to read than the value it checks.

**Fix:** Use `d.get(id).unwrap()` in the three tests and drop the two closures.

### - [x] 1319. The new empty-band sample test makes its temp folder by hand instead of with TestDir. a_sample_in_the_empty_band_goes_on_the_timeline (app.rs:13746-13756) joins temp_dir with the process id, creates the folder and removes only the file at the end; the other tests were moved to test_dir::TestDir in #873 and #905 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 19:28 UTC, commit `82bcaf2f` (Cycle 15 duplicate and filler check)
- **Fixed:** 2026-12-30 22:20 UTC. It uses `TestDir`, which takes its folder away, also when the test fails
- **To verify:** `a_sample_in_the_empty_band_goes_on_the_timeline` (app.rs) leaves no ablecraft-band folder in the temp folder

`src/app.rs:13746`: Example: Every test run leaves an empty ablecraft-band-<pid> folder in the temp folder, and a failing run leaves the WAV in it too.

**Fix:** `let dir = crate::test_dir::TestDir::new("band-1149");` and drop the create_dir_all and remove_file lines.
