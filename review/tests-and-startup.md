# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(116).md`](../ISSUES(116).md).

### - [x] 84. `new_devices_are_made_outside_the_lock` fails at random (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The count of ready-made devices is per thread (`prepared_used()`), so another test's sync can't add to it.

`src/engine.rs:7160`: it compares the process-wide `PREPARED_USED` counter before and after its own
`sync_song` calls, but any other test syncing a Set with new devices at the same time adds to it
(`:3795`), and `assert_eq!` fails although nothing is wrong.

**Fix:** count on the `Rt`, or have `sync_song` return how many ready-made devices it used.

### - [x] 85. The Network Sync test depends on timing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The Network Sync test allows for the beats the session moved on while the test ran, measured.

`src/engine.rs:7066` (`network_sync_starts_in_step_and_trims_the_speed`) stamps the session with
`now_ns()` and checks within 0.05 beats at 2 beats a second, about 25 ms. A busy CI runner that
pauses the test thread longer than that fails it.

**Fix:** pass the clock in (`now` into `set_session`, `play` and `local_clock`), or widen the
tolerance.

### - [x] 86. If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. When DirectX/Vulkan/Metal can't start, the Graphics setting goes back to OpenGL and the error is printed, so the next start opens. An automatic restart in the same launch was not done (a change to restart the program was refused by this session's approvals).

`src/main.rs:279`: when wgpu is chosen in Settings and the graphics driver can't start it,
`run_native` returns an error, `main` returns it, and there is no fallback to OpenGL. The choice is
saved, so every later start fails the same way, with no window and no visible message (only
standard error), unless the person knows to set ABLECRAFT_GRAPHICS. Likely on a virtual machine,
over Remote Desktop, or with an old graphics card.

**Fix:** when `run_native` fails with wgpu, log the error, reset the setting and run again with
OpenGL (`Renderer::Glow`); log any `run_native` error to the log file.

### - [x] 90. The worst findings (#1, #17, #34, #55) have no test (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present, and more High findings have no test: #26 and #27 (extreme packet values), #36 (network paths), #44 (Convolution rebuild), #54 (Main and return lanes in time edits) and #86 (renderer start failure) (second pass of part 7)
- **Fixed:** 2026-12-08 16:11 UTC, on top of commit `394002a`. Each of the four now has its test: #1 `a_panicking_device_never_stops_the_audio`, #17 `the_arrangement_loop_plays_its_first_beat_every_time`, #34 `a_hostile_set_opens_without_a_crash`, #55 `reopening_loads_takes_racks_and_frozen_tracks` (all in FIXED.md, all passing).

No test runs a device that panics on a worker (#1); no engine test turns the arrangement loop on
and checks a note on the loop start on every pass (#17); the `.als` tests open only valid loop
values, not -1e308 or -inf (#34); and the `relink_missing` test (`src/model.rs:4243`) and the
`reload_audio` path have no take-lane clip or racked Simpler (#55). The whole suite is green with
all four bugs in the code, and a fix could break again unnoticed.

**Fix:** add each finding's test together with its fix, failing before the fix and passing after.

### - [x] 94. A test opens the machine's real audio devices (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `missing_audio_devices_are_reported` tests the choosing (`pick_device`) and the message (`missing_device_note`) with a stand-in device list; no real device is opened.

`src/engine.rs:5407` (`missing_audio_devices_are_reported`) opens the real output and input, so
what it does depends on the machine it runs on.

**Fix:** test the reporting with a stand-in device list, not the real hardware.

### - [x] 96. A missing icon file builds the Windows exe without its icon, silently (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. build.rs prints a `cargo:warning` when `assets/icon/ablecraft.res` is missing, and when the target can't take the icon.

`build.rs`: if `assets/icon/ablecraft.res` is missing, the exe is built without its icon and no
warning is printed. The rest of `build.rs` (paths, platform checks) is fine.

**Fix:** print `cargo:warning=` when the file is missing, or fail the release build.

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 229. Any window error switches the Graphics setting back to OpenGL (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-06 18:24 UTC, on top of commit `d1496dd`. The Graphics setting goes back to OpenGL only for the renderer's own start-up error (`eframe::Error::Wgpu`) and only when the setting chose it, not ABLECRAFT_GRAPHICS.

`src/main.rs:307` (the fix for #86) resets the setting on any `Err` from eframe, and also when wgpu was chosen by `ABLECRAFT_GRAPHICS` rather than the setting. An event-loop error unrelated to wgpu changes the person's DirectX choice without asking. The block also sits between the comment about releasing VST3 factories and the code it describes.

**Fix:** reset only for renderer start-up errors, and only when the setting chose wgpu; move the block above that comment.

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

### - [x] 552. `--mcp` exits 0 when the MCP server stops on an error (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)
- **Fixed:** 2026-12-09 13:10 UTC, on top of commit `289c039`. An MCP server that stops with an error exits 1 with the error shown, not 0.

`src/main.rs:262`: an error from `mcp::serve` (stdin or stdout broken, an I/O error) is only logged, then `plugins::finish(0)` runs and `Ok(())` is returned, while every other mode uses `fail` and exits 1. A client or wrapper script sees a normal exit, not a failure.

**Fix:** On Err, `fail(format!("the MCP server stopped: {e}"))` (or `plugins::finish(1)` and exit 1).

### - [ ] 588. `only_one_rewrites_the_golden_data` changes ABLECRAFT_WRITE_GOLDEN while the golden tests run, breaking a re-record (from #91's fix) (Low)

- **Status:** Open
- **Found:** 2026-12-11 13:05 UTC, commit `5315132` (medium review of the changes merged to `main` since `b66a0fa`: the #577–581 fixes, the new interface tests and #582)

`src/golden.rs:401`: the test sets `ABLECRAFT_WRITE_GOLDEN` to "0", "" and "yes", then removes it, in the same process as the golden tests. The documented re-record command `ABLECRAFT_WRITE_GOLDEN=1 cargo test golden` selects this test too; it runs beside the recording tests and takes away the `1` they read through `writing_golden()`. After an intended sound change, while the variable is "0" or gone, the recording tests check against the old data instead of writing it, fail, and part of the golden data isn't re-recorded.

**Fix:** Test a pure helper (`fn write_flag(v: Option<&str>) -> bool`) instead of changing the process environment, or skip the test when the variable is already set.

### - [ ] 589. The test build scans one fixed, guessable temp folder for plug-ins (from #582's fix) (Low)

- **Status:** Open
- **Found:** 2026-12-11 13:05 UTC, commit `5315132` (medium review of the changes merged to `main` since `b66a0fa`: the #577–581 fixes, the new interface tests and #582)

`src/plugins.rs:37`: since #582 every test run scans one fixed folder for plug-ins, `temp_dir()/ablecraft-no-plugins`. On a shared temp folder (Linux `/tmp`) another user can make that folder first and put a plug-in in it; `create_dir_all` accepts the folder that is there, and the test process scans, and may load, it. On a shared CI or development machine, `/tmp/ablecraft-no-plugins/evil.clap` made by someone else is the only plug-in folder `cargo test` scans.

**Fix:** A folder per run again, removed at exit (a `TestDir` kept in a `OnceLock`), or check that the folder is empty and the current user's.
