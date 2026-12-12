# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(89).md`](../ISSUES(89).md).

### - [x] 85. The Network Sync test depends on timing (Low)

- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Status:** Fixed in part
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The Network Sync test allows for the beats the session moved on while the test ran, measured.
- **Note:** 2026-12-12 UTC. The first check is verified: the new `network_sync_check_allows_for_a_paused_test` pauses 200 ms after the first stamp and passes, and fails with the fixed 0.05-beat tolerance put back. The second check ("a little ahead of them") is still timing-dependent: a pause of more than about 75 ms between its stamp and `play()` moves the others from beat 0.1 past the skip window, so the copy waits a bar and `rt.beat < 0.25 + sl` fails (seen with a 200 ms pause: beat -3.5). Still to fix: pass the clock in, or stamp that session relative to the time `play()` reads.

`src/engine.rs:7066` (`network_sync_starts_in_step_and_trims_the_speed`) stamps the session with
`now_ns()` and checks within 0.05 beats at 2 beats a second, about 25 ms. A busy CI runner that
pauses the test thread longer than that fails it.

**Fix:** pass the clock in (`now` into `set_session`, `play` and `local_clock`), or widen the
tolerance.

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 299. The stress report's "Wait now" column times a sync with nothing to do (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `sync_wait` changes the Set before each of the two timed syncs.

`src/stress.rs:352`: each round applies the change with `rt.sync(&s)`, then times `rt.sync_with(&s, copy)` on the same, already-synced Set, so the report compares a real edit with a no-op.

**Fix:** change the Set before each timed call so both columns measure a real edit.

### - [x] 340. The edit fuzz still uses `fix()` where the app now uses `sanitize()` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The fuzz calls `sanitize` after each edit and after reading the saved text back.

`src/stress.rs:308`: after each edit and on the save round trip (line 325) the fuzz calls `fix()`, but the app now runs `sanitize()` after edits and `load_set` runs it on load. Example: a fuzz edit that leaves an out-of-order envelope point or a huge note passes through `fix()` untouched, so the fuzz checks and renders a Set the app would have cleaned, and the round trip no longer matches `load_set`.

**Fix:** call `sanitize()` where the app does: after each edit and after re-reading the saved text.

### - [x] 439. The command-line modes can hang on exit after loading a hosted plug-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. `--export`, `--mcp`, `--make-demo`, `--make-demo3`, `--stress`, `--profile` and `--bench` end through `plugins::finish`, which releases the hosts and ends without the DLL detach when a plug-in was loaded.

`src/main.rs:150`: `--export`, `--mcp`, `--stress`, `--profile` and `--bench` return (or `exit`) before `plugins::shutdown_hosting()` / `finish_without_teardown()`, which the comment at :305 says are needed because some plug-ins deadlock in their DLL detach code. `ablecraft song.ablecraft --export out.wav` on a Set with such a VST3 renders the file and then never exits.

**Fix:** run the same shutdown, and `finish_without_teardown` when `hosted_loaded()`, before every early return.

### - [x] 452. The capacity test and benchmark start mid-song without chasing the notes already sounding (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)
- **Fixed:** 2026-12-06 13:32 UTC, on top of commit `d1496dd`. The capacity test, the edit fuzz and the benchmark start with `Rt::locate` and `Rt::play`, so the notes begun before the start are chased and the session clock starts with the song.

`src/stress.rs:63`: `realtime_factor` sets `rt.beat` and `rt.playing = true` directly instead of `Rt::locate()`/`Rt::play()`, so `chase_pending` is never set and `clock` stays at 0; `bench::render_secs` (`src/bench.rs:87`–88) and `edit_fuzz` (`src/stress.rs:284`) start the same way. Rendering from beat 256 of demo_song3 skips the pad and keys chords begun earlier, so "the drop, every track busy" runs fewer voices and the times-real-time figure is too optimistic.

**Fix:** call `rt.locate(from_beat)` and then `rt.play()` instead of writing the fields.

### - [ ] 628. A benchmark test changes the environment while other tests read it, which can crash the test run at random (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:41 UTC, commit `5e537e9` (medium review of part 7)

`src/bench.rs:376`: `the_profile_leaves_out_the_external_stand_ins` calls `std::env::set_var` and `remove_var` while other tests run on parallel threads; its SAFETY note (only `device_profile` reads this variable) isn't enough, because setenv racing any getenv in the process is undefined on POSIX, and other tests read the environment all the time (`std::env::temp_dir()` reads TMPDIR; `golden.rs` reads `ABLECRAFT_WRITE_GOLDEN` and `ABLECRAFT_GOLDEN_REPORT`). Example: on a Linux CI run glibc's setenv reallocates `environ` while another test's getenv walks it, and the test binary segfaults or reads garbage.

**Fix:** pass the filter to `device_profile` as a parameter (e.g. `device_profile_for(only: Option<&str>)`), read the variable in `main`, and drop the `set_var`/`remove_var` from the test.

### - [ ] 629. The edit fuzz deletes scenes with its own copy of the steps, not the app's (#184 again) (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:41 UTC, commit `5e537e9` (medium review of part 7)

`src/stress.rs:256`: the fuzz skips `renumber_scenes`, never shortens a frozen track's kept `fz.slots`, and skips `remap_scene_rows`, so it never runs the real path and can build Sets the app never makes (the copied-routine gap #184 fixed for returns). Example: a bug in `remap_scene_rows` or in frozen-slot handling never shows in `--stress` or in `random_edits_keep_the_set_whole`.

**Fix:** move `delete_scene`'s body into a `Song` method called from `App::delete_scene` and from the fuzz, and have `check()` compare frozen slot counts with the scenes.

### - [ ] 630. A manual table cell with bold or italic text can be measured one line short and overlap the next row (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:41 UTC, commit `5e537e9` (medium review of part 7)

`src/manual_pdf.rs:354`: `count_lines` adds the space between words only when `k > 0` within one run, while `flow` also adds it where the previous run ended with a space, so a cell like `text **bold**` is measured one space narrower than it is drawn. Example: a cell whose text plus the missing spaces just passes the column width: `count_lines` says 1 line, `flow` draws 2, the row is one line tall, and the second line overlaps the next row in the PDF.

**Fix:** track `space_next` in `count_lines` exactly as `flow` does, or share one word-splitting helper between them.
