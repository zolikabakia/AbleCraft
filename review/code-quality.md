# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

### - [x] 1568. The theme tests' turn-taking lock is left over: since #1479 `in_use` (theme.rs:283-290) keeps the theme, brightness and saturation in a thread_local in tests, so no test can switch another's theme (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:47 UTC, commit `486c0b95` (Cycle 18 duplicate and filler check)
- **Fixed:** 2026-12-31 10:27 UTC. Taken out: the lock, its callers and the test of it (FIXED.md #177 names that test: since #1479 each test thread has a theme of its own)
- **To verify:** The theme tests in `theme`, `craftui`, `dialogs`, `scripteditor` and `view_tests` pass side by side

`src/theme.rs:820`: Still there: THEME_TURN and turn() with a doc comment calling the theme 'app-wide' (theme.rs:820-824), its callers at theme.rs:828, 858, 891, 917 and 986-987, craftui.rs:185-186, dialogs.rs:1291-1292, scripteditor.rs:580 and view_tests.rs:451, and the test the_craft_theme_test_waits_its_turn (craftui.rs:204-220), which only checks that the lock blocks. Example: About 35 lines guard against a race that can no longer happen; the comments say the theme is shared between tests when it is not, theme tests wait for each other for nothing, and one test sleeps 500 ms on every run to check the lock.

**Fix:** Delete THEME_TURN, turn(), every `let _turn/_t/_theme = ...turn();` line with its 'in turn with' comment, and the_craft_theme_test_waits_its_turn; keep the set(was)/set(before) restores, which still matter when tests share one thread. FIXED.md row #177 names the deleted test as its proof, so a reviewer should note there that #1479's per-thread theme replaced it.

### - [x] 1569. quick_hits_dont_run_into_each_other (461-465 and 477-484) repeats the set-up of a_drum_loops_quiet_start_is_no_hit (435-448): an empty Set at a tempo, one audio track, a clip playing the samples x in slot 0, track and clip picked, convert_to_midi("drums"), then the same long search for the new MIDI track's clip (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:47 UTC, commit `486c0b95` (Cycle 18 duplicate and filler check)
- **Fixed:** 2026-12-31 10:27 UTC. One helper each for the Set, for Convert and for the clip it makes
- **To verify:** `convert::tests` (the two tests, and the new one of #1536)

`src/convert.rs:461`: Only the tempo, the clip's length and name, and warp on or off differ. Example: About 13 lines are written twice; a change to how a clip is picked or where Convert puts its result has to be made in both tests.

**Fix:** One test helper in that module, e.g. `fn drums_of(x: Vec<f32>, tempo: f64, beats: f64, warp: bool) -> Clip`, called by both tests (setting warp and warp_bpm = tempo when warp is true).

### - [x] 1570. a_waveform_is_drawn_as_it_plays (373-395) repeats the set-up of an_arrangement_clip_is_drawn_as_it_plays (260-281): new_app in the Arrangement, the loop/start/end/looping values put on the clip, the clip placed with its offset in the lane or in a new take lane, finish_edit, zoom 40 and scroll 0, a 1400x700 Harness drawn twice, and the ruler's left edge (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:47 UTC, commit `486c0b95` (Cycle 18 duplicate and filler check)
- **Fixed:** 2026-12-31 10:27 UTC. One helper places the clip and draws it (`drawn_clip`); show_takes is set where it was
- **To verify:** `bars_tests::an_arrangement_clip_is_drawn_as_it_plays`, `bars_tests::a_waveform_is_drawn_as_it_plays`

`src/bars_tests.rs:373`: The cases also have the same six fields. Example: About 15 lines are written twice; a change to the take lanes, the zoom fields or the ruler's id has to be made in both tests.

**Fix:** A helper such as `fn drawn_clip(app: &mut App, track: usize, placed: ArrClip, take: bool) -> (Harness, f32)` that places the clip, draws it and returns the harness and the ruler's left edge. Set show_takes only where the first test does today (it sets it, the new test does not), or check first that setting it in both changes nothing.

### - [x] 1571. The two new test modules start_marker_tests and edge_tests each have their own `with` (1569-1578 and 1864-1875): the same empty Set, MIDI track, clip "c" with looping set, one ArrClip at 0 and song.fix() (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:47 UTC, commit `486c0b95` (Cycle 18 duplicate and filler check)
- **Fixed:** 2026-12-31 10:27 UTC. One module, with one helper that places a clip and one that plays it
- **To verify:** `clippanel::edge_tests`

`src/clippanel.rs:1569`: Both also write out the same render check (1607-1613 and 1985-1994): tempo 120, a duo_synth as the track's only device, fix, render_track at 8,000 Hz and the same `peak` closure. The first module also spells out a Note (1605) that edge_tests::note (1859) makes. Example: About 15 lines are written twice in one file by the same fix run; a change to the clip panel's test set-up or to render_track has to be made in both modules.

**Fix:** Move start_stays_before_the_end_and_can_pass_the_loop into edge_tests; build both `with` variants on one helper that takes the finished Clip and its placed length (64 or 16 beats); add one helper that puts the synth on, renders and gives the peak between two frames; use note() at 1605. Keep edge_tests' pr_grid and view settings in its own variant.
