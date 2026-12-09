# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 83. The "sounds the same with threads" tests can pass without testing anything (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca` (part 7 of the full `src/` review)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The two thread tests set the engine's own thread count (`Rt::threads_here`) and count its own shared blocks (`Rt::blocks_shared`), so tests running alongside can't change them; each checks one thread shares nothing and more threads share something.

`src/engine.rs:7753` (`sharing_tracks_out_sounds_the_same`) and `:7816`
(`groups_sidechains_and_routing_share_out_and_sound_the_same`) write the global `perf::THREADS` and
read the global `perf::PARALLEL_BLOCKS` while cargo runs tests in parallel; `perf::threads()` is
read on every render (`:2616`), and `Prefs::load()` (reached from `als.rs` and `library.rs` code)
also writes THREADS, REST and FLUSH_DENORMALS from the machine's real settings, because no test
sets ABLECRAFT_HOME. One test's "1 thread" render can run with 8 threads, so a parallel render is
compared with another parallel render and a threading bug goes unseen; or it fails for no reason.

**Fix:** pass the thread count into the `Rt` (or hold a test-wide lock around these globals), count
parallel blocks on the `Rt`, and set ABLECRAFT_HOME to a temporary folder for the test run.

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

### - [x] 89. The device golden test checks nothing for 19 of its runs (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The golden runs load a fixed generated sample (`test_sample`) into the sample instruments and play note 36 on the drum instruments; re-recording fails when a sound device's run is silent. Re-recorded: only the sample and drum instruments, Stutter Repeat and Expander/Gate changed.

`src/golden.rs:151` (`every_device_sounds_as_recorded`): in `tests/golden/devices.json` the runs for
sampler, multi_sampler, drum_kit, drum_sampler, drum_synth, grain_cloud, grain_player, cycle_blend
and ext_inst (default and moved), and tuner@moved, are all exactly zero: the sample instruments get
no sample, and drum_synth gets C3, which it doesn't play. A change to how they sound still passes.

**Fix:** load a fixed generated sample into the sample-based instruments, play a note the drum
instruments use (such as 36), and make recording fail when an instrument's run is all silent.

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

### - [x] 91. Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The golden tests re-record only with `ABLECRAFT_WRITE_GOLDEN=1` exactly (`writing_golden`), and say so when they do.

`src/golden.rs:140`: the golden tests check `var_os(..).is_some()`, so `ABLECRAFT_WRITE_GOLDEN=0`
or an empty value also rewrites `tests/golden/*.json` from the current code and passes. A changed
sound is then recorded as correct and committed.

**Fix:** re-record only when the value is exactly `1`, and warn (or fail on CI) when recording.

### - [x] 93. The codec and export tests only check the left channel (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The export and codec tests check both channels, each with its own signal (WAV, FLAC, MP3, Ogg).

`src/codec_tests.rs:73` and `:97`, and `src/engine.rs:6414`, never look at channel 1, so a writer
that swaps or duplicates channels passes.

**Fix:** put a different signal in each channel and check both.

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

### - [x] 180. The sound comparisons in tests miss NaN (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 7)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `golden::difference` and `level_change_db`, the codec tests' `worst` and the thread tests' `worst_difference` count a value that isn't a number as an infinite difference.

`src/golden.rs:134` (`difference`), the codec tests' `worst` (`src/codec_tests.rs:53`, `:73`) and the
two "sounds the same with threads" tests (`src/engine.rs:7769`, `:7834`) fold with `f32::max`,
which drops NaN, so an export or render that turns NaN still passes.

**Fix:** fail first if any value is not finite, or count NaN as an infinite difference.

### - [x] 181. 68 device golden runs are just the input passed through (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. Devices with no sound of their own (MIDI effects, modulators, rack, `ext_`, the meters, Surround Panner) aren't counted; re-recording fails when a sound device's run is the input as it came, but for a named list of ones neutral at their defaults; Stutter Repeat, Expander/Gate and the Sampler get settings that make them act (`acting`).

`src/golden.rs:74`: effects get only audio, so every MIDI effect and modulator, plus rack and
`ext_fx`, only pass the input along; the moved runs of Beat Repeat, Expander/Gate, Surround Panner
and Spectrum equal the input too. A change that breaks Beat Repeat still passes. Separate from #89
(all-zero runs).

**Fix:** list the devices with no sound of their own and leave them out of the count; fail
recording when a sound device's run equals the input; give Beat Repeat and the gate settings that
make them act.

### - [x] 182. The device golden test skips devices missing from the recording (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `every_device_sounds_as_recorded` fails on any device run that plays but isn't in the recording, but for a named list (`NOT_RECORDED`, empty today).

`src/golden.rs:151`: recording drops devices that weren't repeatable or gave NaN, and the check
only loops over the recorded ones, so Grain Stream and Grain Studio (`src/fx.rs:1467`–`:1468`) and
any device added later are never tested.

**Fix:** fail on devices present now but not recorded; keep the ones left out on purpose in a named
list.

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 184. The edit fuzz copies #56's bug and cannot see that kind of damage (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-08 16:11 UTC, on top of commit `394002a`. The edit fuzz removes a return with the app's own routine (`Song::remove_return`), and `check()` also fails on a Send lane for a return that is gone, a device id twice anywhere in the Set (racks and kits included), and a tempo, fader, pan or send that isn't a real number.

`src/stress.rs:217` removes a return's send with `truncate` (dropping the last, not the removed one)
and edits the model directly, not through the app's paths; `check()` only compares counts, so
`--stress` reports "No problems" with #54 and #56 in the code.

**Fix:** delete returns with the app's routine, and extend `check()` to unique device ids (racks
included), finite tempo and volumes, and Send lanes that point at a return that exists.

### - [x] 189. The benchmark report says "best of three" but runs five (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The benchmark's rounds are `bench::ROUNDS` and the report says "best of 5 runs" from it.

`src/bench.rs:217` writes "best of three" while the rounds run `0..5` (`:154`).

**Fix:** build the text from the round count.

### - [x] 190. The codec tests leave their files in the temp folder (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. The codec tests remove each file once read, and the folder with the last of them.

`src/codec_tests.rs:8`: every test run leaves a new `ablecraft-codec-<pid>` folder of audio files.

**Fix:** remove the files and folder after reading them back, or use a self-cleaning temp folder.

### - [x] 191. A test helper returns a constant that looks like a measurement (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `quiet_after` returns only the peak.

`src/engine.rs:5839`: `quiet_after` in `play_test_no_note_hangs` returns `(peak, 0.0)`; the second
value is always 0.0 and every caller ignores it.

**Fix:** return only the peak.

### - [x] 229. Any window error switches the Graphics setting back to OpenGL (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-06 18:24 UTC, on top of commit `d1496dd`. The Graphics setting goes back to OpenGL only for the renderer's own start-up error (`eframe::Error::Wgpu`) and only when the setting chose it, not ABLECRAFT_GRAPHICS.

`src/main.rs:307` (the fix for #86) resets the setting on any `Err` from eframe, and also when wgpu was chosen by `ABLECRAFT_GRAPHICS` rather than the setting. An event-loop error unrelated to wgpu changes the person's DirectX choice without asking. The block also sits between the comment about releasing VST3 factories and the code it describes.

**Fix:** reset only for renderer start-up errors, and only when the setting chose wgpu; move the block above that comment.

### - [x] 298. The edit fuzz never plays most of the Sets it makes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-08 16:11 UTC, on top of commit `394002a`. The edit fuzz launches scenes at once and moves the playhead onto the placed clips, with Chase MIDI Notes on, so its short renders play the Sets it makes; the test asks that it played notes (84 now, 8 before).

`src/stress.rs:315`: slot clips are never launched and the arrangement moves 256 frames every 4 steps, so the 600-step test renders about 0.8 s: clips at beats 2–63 and every session clip's notes are never played, and a clip that makes NaN or panics passes `random_edits_keep_the_set_whole`.

**Fix:** launch some filled slots (or a scene) and jump `rt.beat` to the placed clips, or render longer, before checking `rt.out`.

### - [x] 299. The stress report's "Wait now" column times a sync with nothing to do (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `sync_wait` changes the Set before each of the two timed syncs.

`src/stress.rs:352`: each round applies the change with `rt.sync(&s)`, then times `rt.sync_with(&s, copy)` on the same, already-synced Set, so the report compares a real edit with a no-op.

**Fix:** change the Set before each timed call so both columns measure a real edit.

### - [x] 302. The stacked stress Set is not mixed as its comment says (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `stacked_song` turns every copy down alike, the first too, and keeps no volume lane on any of them.

`src/stress.rs:43`: only the added copies are turned down, and the kept volume automation sets the fader anyway, so with `demo_song3`'s fade lanes all 64 copies play at full level and the capacity test renders a heavily clipped mix.

**Fix:** turn down every copy, and scale or remove the copied volume lanes.

### - [x] 303. `--profile` lists the External Instrument stand-in as a real device (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `--profile` leaves out every `ext_` stand-in.

`src/bench.rs:288` leaves out `ext_fx` but not `ext_inst`, both `fx4::Modulator` stubs (`src/fx.rs:1418`), so it shows an instrument costing ~0 ns.

**Fix:** skip every `ext_` id, as `stress::edit_fuzz` does.

### - [x] 304. Re-recording the demo Set golden file fails without `tests/golden/` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `the_demo_set_renders_as_recorded` makes `tests/golden/` before re-recording.

`src/golden.rs:202`: `the_demo_set_renders_as_recorded` writes without creating the folder; if it runs before the device test, `ABLECRAFT_WRITE_GOLDEN=1` panics with "No such file or directory".

**Fix:** call `create_dir_all` on the parent first, as `every_device_sounds_as_recorded` does.

### - [x] 340. The edit fuzz still uses `fix()` where the app now uses `sanitize()` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The fuzz calls `sanitize` after each edit and after reading the saved text back.

`src/stress.rs:308`: after each edit and on the save round trip (line 325) the fuzz calls `fix()`, but the app now runs `sanitize()` after edits and `load_set` runs it on load. Example: a fuzz edit that leaves an out-of-order envelope point or a huge note passes through `fix()` untouched, so the fuzz checks and renders a Set the app would have cleaned, and the round trip no longer matches `load_set`.

**Fix:** call `sanitize()` where the app does: after each edit and after re-reading the saved text.

### - [x] 398. The every-control test silently skips any device whose two renders differ (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `every_control_changes_the_sound` lists every device it couldn't check and fails, but for a named list of ones that use chance (`UNREPEATABLE`, empty today).

`src/fx_sweep.rs:156`: when `differs(&base, &again)` is true the device is skipped with `continue` and no message, so a device that turns nondeterministic (a clock-seeded noise source, builder-thread timing) drops out with all its controls unchecked while the test still passes.

**Fix:** record skipped devices and fail (or at least list them) unless they are on an explicit allow-list.

### - [x] 439. The command-line modes can hang on exit after loading a hosted plug-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. `--export`, `--mcp`, `--make-demo`, `--make-demo3`, `--stress`, `--profile` and `--bench` end through `plugins::finish`, which releases the hosts and ends without the DLL detach when a plug-in was loaded.

`src/main.rs:150`: `--export`, `--mcp`, `--stress`, `--profile` and `--bench` return (or `exit`) before `plugins::shutdown_hosting()` / `finish_without_teardown()`, which the comment at :305 says are needed because some plug-ins deadlock in their DLL detach code. `ablecraft song.ablecraft --export out.wav` on a Set with such a VST3 renders the file and then never exits.

**Fix:** run the same shutdown, and `finish_without_teardown` when `hosted_loaded()`, before every early return.

### - [x] 447. The command tests pass for ids that have no handler (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `every_ctrl_or_alt_command_runs` searches only the code before the tests; the menu test checks each menu-bar command by id.

`src/command_run.rs:397`: `every_ctrl_or_alt_command_runs` searches all of `command_run.rs`, its own test cases included, so an id named in `keys_reach_their_commands` (`create.take_lane`, `edit.insert_silence`, …) passes with its `run_command` arm deleted; `the_menus_take_their_shortcuts_from_the_catalog` (`src/commands.rs:250`) counts calls rather than checking each id.

**Fix:** search only the text before `#[cfg(test)]`, and check each menu-bar id one by one.

### - [x] 452. The capacity test and benchmark start mid-song without chasing the notes already sounding (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)
- **Fixed:** 2026-12-06 13:32 UTC, on top of commit `d1496dd`. The capacity test, the edit fuzz and the benchmark start with `Rt::locate` and `Rt::play`, so the notes begun before the start are chased and the session clock starts with the song.

`src/stress.rs:63`: `realtime_factor` sets `rt.beat` and `rt.playing = true` directly instead of `Rt::locate()`/`Rt::play()`, so `chase_pending` is never set and `clock` stays at 0; `bench::render_secs` (`src/bench.rs:87`–88) and `edit_fuzz` (`src/stress.rs:284`) start the same way. Rendering from beat 256 of demo_song3 skips the pad and keys chords begun earlier, so "the drop, every track busy" runs fewer voices and the times-real-time figure is too optimistic.

**Fix:** call `rt.locate(from_beat)` and then `rt.play()` instead of writing the fields.

### - [x] 454. The giant-Set report says it reopened whole after comparing only the track count (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)
- **Fixed:** 2026-12-06 13:32 UTC, on top of commit `d1496dd`. The giant-Set report says it opened whole only when the Set read back writes the very same text as was saved.

`src/stress.rs:438`: `copy.tracks.len() == g.tracks.len()` is always true, so a save/open that loses clips, notes or scenes still prints "It opened whole."

**Fix:** compare `serde_json::to_string(&back)` with `text`, or at least the clip and note counts, as `edit_fuzz` does.

### - [x] 482. With an unknown ABLECRAFT_GRAPHICS value, a DirectX start that fails no longer puts the setting back (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-07 01:31 UTC, commit `d1496dd` (verifying the fixes, on the uncommitted tree)
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `wgpu_by_setting` is `wgpu && (env.is_none() || !known)`: an unknown ABLECRAFT_GRAPHICS leaves the choice, and the put-back, to the setting.

`src/main.rs:403`: `wgpu_by_setting` is `wgpu && env.is_none()`. Since the fix for #188 an unknown value (say `ABLECRAFT_GRAPHICS=vulkn`) lets the Graphics setting decide, but the variable is still set, so when the setting's DirectX then fails to start, the fix for #86 doesn't put the setting back to OpenGL. Every start fails the same way while the variable stays set.

**Fix:** count the setting as the chooser whenever `graphics_choice` fell back to it: `wgpu && (env.is_none() || !known)`.

### - [ ] 483. The two new FFT misuse tests fail in CI, which tests the release build (Medium)

- **Status:** Open
- **Found:** 2026-12-09 06:57 UTC, commit `390eb8a` (medium review of part 1, the audio engine)

`src/fft.rs:141` (`misuse_tests`): `a_small_scratch_is_caught` and `a_short_buffer_is_caught` are `#[should_panic]`, but the panics come only from `debug_assert!`, which is off in the release build CI tests (`cargo test --release` in `build.yml:157` and `review.yml:126`; `[profile.release]` doesn't turn debug assertions on). In CI the small scratch is used without a panic and the short buffer is zeroed, so both fail with 'test did not panic as expected' and the build goes red (see #25).

**Fix:** Mark both tests `#[cfg(debug_assertions)]`, or make the checks run in every build profile.

### - [ ] 549. `--stress` exits 0 when the giant Set doesn't reopen whole (#186 again) (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/main.rs:332`: the exit code looks only for '**Problem:**' in the report, but the giant-Set check writes '**It did not open whole.**' instead (`src/stress.rs:495`). A change that breaks saving clips or notes in the giant Set is reported in the text while the process exits 0, so CI and scripts running `--stress` see a pass.

**Fix:** Write a '**Problem:**' line there too, or have `stress::run` return a pass/fail flag beside the report and set the exit code from it.

### - [ ] 550. The edit fuzz can't see a device that crashes during its renders (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/stress.rs:366`: the engine catches a device's panic, switches it off, silences it and counts it in `DSP_PANICS`, but the fuzz only checks that the output is finite. A random control value that makes a built-in effect panic in `process` leaves the output finite, so `edit_fuzz` returns Ok, the report says 'No problems', and both `--stress` and `random_edits_keep_the_set_whole` pass with a crashing device.

**Fix:** Read `crate::engine::DSP_PANICS` (or the `faulted` flags in `rt`) before and after each render, and return an error naming the step when it rises.

### - [ ] 551. The panic tests can fail at random on the shared panic counter (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/engine.rs:9457`: they assert exact rises in the global `DSP_PANICS` (`- before == 1`, `== broken`), but `ONE_AT_A_TIME` keeps only those three tests apart; any test running at the same time that faults a device (the edit fuzz with random controls, a NaN reset that panics) adds to it. `a_panicking_device_never_stops_the_audio` reads `before`, another test's device faults, and it sees 5 instead of 4 and fails with nothing wrong.

**Fix:** Count faults per engine (a counter on `Rt` the tests read), or count the `faulted` flags on the test's own devices.

### - [ ] 552. `--mcp` exits 0 when the MCP server stops on an error (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/main.rs:262`: an error from `mcp::serve` (stdin or stdout broken, an I/O error) is only logged, then `plugins::finish(0)` runs and `Ok(())` is returned, while every other mode uses `fail` and exits 1. A client or wrapper script sees a normal exit, not a failure.

**Fix:** On Err, `fail(format!("the MCP server stopped: {e}"))` (or `plugins::finish(1)` and exit 1).

### - [ ] 553. The rule that puts the Graphics setting back to OpenGL has no test, though it has broken three times (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/main.rs:423`: the rule is spread through `main()` (`wgpu_by_setting`, the `!shots` check, `matches!(e, eframe::Error::Wgpu(_))`), and only `graphics_choice` is tested, though it has gone wrong in #86, #229 and #482. A later change to how `wgpu_by_setting` is worked out could leave the setting on after a failed DirectX start, so AbleCraft never opens again, with no test to catch it.

**Fix:** Move the decision into a pure function (for example `fn reset_graphics(env, known, wgpu, shots, err_is_wgpu) -> bool`) and test its cases: the variable set or unset, an unknown value, a screenshot run, an error that isn't wgpu's.

### - [ ] 554. `play_test_no_note_hangs` passes in its Latch and Echo cases even if no note ever sounds (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/engine.rs:7421`: in the Latch Toggle and Echo cases it only checks that the track is quiet at the end (`left < 1e-4`), never that the instrument sounded; only the transpose case checks that sound came out. A change that makes `midi_latch` or `midi_echo` drop every note leaves the track silent and the test passing for all four instruments.

**Fix:** In each `play` closure, check the track's peak after the first note-on, as the transpose case does, before letting go.

### - [ ] 555. Command-line options that don't apply to the chosen mode are ignored without a word (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/main.rs:170`: `--loop` or `--demo3` without `--export`, `--demo3` with a Set named, a second Set with `--export`, and `--screenshot`, `--control` or `--arrangement` with a mode like `--stress` all parse and are ignored. `ablecraft a.ablecraft b.ablecraft --export mix.wav` exports only a.ablecraft and exits 0; `--loop --export out.wav --demo3 song.ablecraft` exports song.ablecraft and drops `--demo3`.

**Fix:** After parsing, refuse (or warn about) options the chosen mode doesn't use, and more than one Set with `--export`.

### - [ ] 556. The error for two modes at once names only 7 of the 12 modes (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:52 UTC, commit `4581c79` (medium review of part 7, tests and the rest)

`src/main.rs:158`: the message leaves out `--mcp-stdio`, `--make-demo3`, `--help` and `--version`, and `USAGE` doesn't list `--help` either. `ablecraft --help --version` exits 2 with 'give one of --export, --docs, --mcp, --make-demo, --stress, --profile, --bench at a time', naming neither flag typed.

**Fix:** Name every mode flag in the message (or the two that clashed), and add `--help` to `USAGE`.
