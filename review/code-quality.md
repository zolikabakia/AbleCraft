# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

### - [x] 1401. The doc comment on port() describes the struct Out below it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. The line stands above `struct Out` now, in its own words, and `port()` says what it does
- **To verify:** Reading `src/note_tests.rs`: only comments changed

`src/note_tests.rs:70`: Line 70 says 'A MIDI port that writes down, for `k` blocks, each note's pitch, start and end (in blocks)', but port() (71) only connects a channel as 'Synth A'. The writing down is done by Out (79) and Out::run (86), which have no doc. Example: A reader looks in port() for block counting that isn't there, and Out is undocumented.

**Fix:** Move the line above `struct Out` (before its #[derive]) and give port() its own, e.g. '/// Connects a MIDI port named "Synth A"; what is sent to it.'

### - [x] 1402. In tidy_track, the new loop over a zone's gain, tune, pan and track (3605-3611) writes out the body of held32 (3509-3515), which is in scope and is used a few lines below for pad_mix and the chains (3622-3632) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 01:56 UTC. The loop calls `held32`, now one function for `sanitize` and `Expr::tidy`
- **To verify:** the whole suite (`sanitize`'s tests)

`src/model.rs:3605`: The fallback is 0.0 in both. Example: Two copies of the non-finite/clamp/mark-changed rule in one function; a change to one misses the other.

**Fix:** Replace the loop body with `held32(v, lo, hi, 0.0, changed);`.

### - [x] 1403. The new volume_norm (825) and pan_norm (830) give names to formulas that are still written out elsewhere (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. `volume_norm` and `pan_norm` are called in all the places named, and the two closures and `demo_song3`'s `vol` are gone. Looked for `/ 76.0` in all of `src/`: only `engine.rs`'s (without the limit, on purpose) and the fader's own steps are left
- **To verify:** No new test: what runs is the same, and a test of the wording of the code would prove nothing. `als` and `demo` tests, the golden sounds, and the Arrangement's and Session's fader tests cover the callers

`src/model.rs:825`: `((db + 70.0) / 76.0).clamp(0.0, 1.0)` is at als.rs:50, arrange.rs:3075, session.rs:2493, demo.rs:410 (closure vol), demo_song3.rs:34 (fn vol) and model.rs:5675 (closure vol_norm); pan's is at als.rs:53. engine.rs:2863 has both without the clamp, so leave that one. Example: The fader range -70..+6 dB is spelled out in 7 places; a change to one makes imported or drawn volumes disagree with recorded automation.

**Fix:** Call crate::model::volume_norm / pan_norm in those places and delete the two closures and demo_song3's vol.

### - [x] 1404. keep_leaving_patches adds another hand-written read-only walk through rack chains and kit returns (5033-5042) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 01:48 UTC. `Device::each_inside` beside `each_deep`, used in the six places named and in four more found (the Set's samples in `Song::audio_refs`, sidechain sources, Cycle Blend's analyses, the stress run). The walks that stop early or need the parent stay
- **To verify:** the whole suite; `grep 'chains.iter().chain(' src` finds only those

`src/app.rs:5033`: The same recursion is at app.rs:8172-8179 (each), missing.rs:41-53 (walk), missing.rs:371-380 (names) and model.rs:4227-4235 (device_uids_deep). Device::each_deep (model.rs:1634) exists only for &mut, so the new test helper patch_tests.rs:41-51 (plugins_of) clones every device just to call it. #1312 covered only the mutable walks. Example: Each new question about nested devices brings another copy; one that forgets kit_returns silently misses the devices on a kit's returns.

**Fix:** Add a read-only twin beside each_deep, `pub fn each_inside(&self, f: &mut dyn FnMut(&Device))` (the device itself first, then chains and kit returns), and use it in those six places.

### - [x] 1405. The Auto Pan display works out the bar length at the playhead from sig_at (733 and 735: `num as f64 * 4.0 / den.max(1) as f64`), although Song::bar_info (model.rs:3361) already returns the length of the bar a beat falls in, with the same 1e-9 tolerance at a signature change (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. The display takes the bar's length from `Song::bar_info`
- **To verify:** No new test: what runs is the same, and a test of the wording of the code would prove nothing. `auto_pan_rate_tests::the_auto_pans_display_says_the_speed_heard` (in 4/4 and 3/4)

`src/detail.rs:733`: Example: One more copy of the signature-to-beats formula (also at model.rs:2258, 3348 and 3354) to keep in step.

**Fix:** Drop line 733 and use `let time = (tempo, self.song.bar_info(self.rv.beat).2);`.

### - [x] 1406. The lowest and highest pitch of the picked notes is folded by the same expression in three places: clippanel.rs:867 (new, Pitch box), detail.rs:2579 (new, note drag) and detail.rs:2759 (arrow keys): `fold((127, 0), /(l, h), n/ (l.min(n.pitch as i32), h.max(n.pitch as i32)))` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. `transform::pitch_span` is the one place; the Pitch box, the note drag and the arrow keys call it, each with its own limit rule. The MPE view's fold is another thing (rows to show, with a range for no notes)
- **To verify:** No new test: what runs is the same, and a test of the wording of the code would prove nothing. `clippanel`'s `the_pitch_box_keeps_a_chord_at_the_ends_of_the_range`, `detail`'s `arrow_keys_keep_a_phrases_shape` and the note drag's test (#1279)

`src/clippanel.rs:867`: The two new ones also share `.clamp(-low, 127 - high)`. Example: The rule that keeps a chord whole at the ends of the range has already been fixed place by place (#1147, #1279, #1293); a further copy can be missed again.

**Fix:** One helper, e.g. `pub fn pitch_span(pitches: impl Iterator<Item = u8>) -> (i32, i32)` in transform.rs, called from all three; keep each place's own limit rule (the arrow keys refuse an octave that doesn't fit).

### - [x] 1407. The new test dropping_several_files_keeps_them_all declares `struct Dropped(PathBuf)` with its egui::DroppedFile impl (13446-13456), line for line the one inside a_dropped_set_asks_before_it_opens (12520-12530) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. One `testui::Dropped`, used by both tests
- **To verify:** `a_dropped_set_asks_before_it_opens`, `dropping_several_files_keeps_them_all`

`src/app.rs:13446`: Example: 11 duplicate lines; a change to egui's DroppedFile trait has to be made twice.

**Fix:** Move one copy to a shared test place (e.g. src/testui.rs, as pub(crate)) and delete both local ones.

### - [x] 1408. overflow_tests gained the helpers shown() (940-956) and reach() (963-972), but the older test in the same module still writes both out. a_twelve_chain_rack_lets_the_last_chain_and_device_be_picked builds and draws the same rack on an Audio track in a 1600x300 harness (894-911) and has two click-the-arrow-until-drawn loops. an_extracted_chain_stays_off_or_soloed (new, 862-872) and the new Auto Pan test in devview.rs (794-802) repeat the same 'devices on the track, select it, Devices panel, harness, two frames' set-up (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. The twelve-chain test uses `shown()` and `reach()`; the drawing half is `testui::shown_devices`, used by the Extract Chain and Auto Pan tests and by three more that wrote it out (pan readout, external devices in racks, Chorus names)
- **To verify:** `rackview` and `devview` tests

`src/rackview.rs:940`: Example: About 25 duplicate lines in one module, and about 8 more in each of the other two tests.

**Fix:** Use shown() and reach() in the twelve-chain test. Optionally move the drawing half of shown() (from finish_edit on, with the harness size as a parameter) to a shared test helper for the other two.

### - [x] 1409. clip() (32-36) and set() (39-51) repeat clip() and set() of engine.rs's cycle14_tests (11207-11211 and 11214-11225): the same note literal, and the same 120 BPM Set with n duo_synth MIDI tracks (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. `note_tests` calls `cycle14_tests`' `clip()` and `set()`, with only the clip's name and the tracks' names of its own
- **To verify:** `engine::note_tests`, `engine::cycle14_tests`

`src/note_tests.rs:32`: The only differences are the fixed clip name and the track names '1 T'...; cycle14's `s.quant = 4.0` is already Song::empty's default. Example: About 15 duplicate lines of engine test set-up; a new field on Note has to be added in both.

**Fix:** Make cycle14_tests' two functions pub(super). In note_tests call them, keeping only a small wrapper that sets the track names (and calls fix() again) and one that passes the clip name.

### - [x] 1410. The latest run wrote the primary-button event by hand 7 more times: ride.rs:266, arrange.rs:3909 and 4023, clippanel.rs:1524 and 1652, rackview.rs:1015 and 1048 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 01:04 UTC. `testui::button` makes the event, in the seven named places and the 34 older ones that wrote the same
- **To verify:** the whole suite; `grep PointerButton::Primary src` finds only those with keys held

`src/ride.rs:265`: Each is `Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }`, and about 25 older closures in the tests are the same. testui.rs has click() and click_label() but nothing for a press or release alone. #1316 covered only one module's three clicks. Example: Every new drag test brings its own copy; a change in egui's event has to be made in over 30 places.

**Fix:** Add `pub fn button(pos: Pos2, pressed: bool) -> egui::Event` to src/testui.rs and use it in these seven; the older closures can follow. Leave the ones that set modifiers.

### - [x] 1411. Three clip panel tests write out the same way of showing an Arrangement clip in a 1500x1400 harness: 1507-1515 (new, #1255), 1642-1650 (new, #1293) and 1684-1692 (new, #1299): finish_edit, sel.set_clip(Arr(t, i)), detail = Clip, show_detail = true, Harness::new(1500.0, 1400.0), then the detail view drawn (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. `testui::shown_clip` shows the clip in all three tests
- **To verify:** `clippanel` tests of #1255, #1293 and #1299

`src/clippanel.rs:1508`: Example: About 7 duplicate lines in each of three tests.

**Fix:** One test helper in clippanel.rs, e.g. `fn shown(app: &mut App, t: usize, i: usize) -> Harness`, that does this and draws two frames. The #1293 test then sets its picked notes and draws once more.

### - [x] 1412. Two tests append a smpl chunk to a WAV file and correct its RIFF length with the same lines: 795 and 802-807 (a_wavs_own_loop_is_played) and 859 and 862-867 (new, a_samples_own_root_and_the_key_tracking_are_heard) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. A helper `add_smpl` in `sfz.rs`'s tests, called from both
- **To verify:** `a_wavs_own_loop_is_played`, `a_samples_own_root_and_the_key_tracking_are_heard`

`src/sfz.rs:861`: Only the chunk's bytes and the file names differ. Example: About 8 duplicate lines of WAV byte handling.

**Fix:** A test helper `fn add_smpl(from: &Path, to: &Path, smpl: &[u8])` that reads, appends, corrects the length and writes; call it from both.

### - [x] 1413. One line looks up `crate::fx::info("stereo_utility").unwrap().params[0]` four times to choose the control's other end, after line 265 has looked it up already (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:54 UTC, commit `f6caacae` (Cycle 16 duplicate and filler check)
- **Fixed:** 2026-12-31 02:46 UTC. The control is looked up once
- **To verify:** The `patch_tests` test of closing with a plug-in's window open

`src/patch_tests.rs:267`: Example: A line of over 200 characters that hides a simple choice between min and max.

**Fix:** `let p = &crate::fx::info("stereo_utility").unwrap().params[0];`, then `let pid = p.id;` and `let new = if v(&app) == p.max { p.min } else { p.max };`.
