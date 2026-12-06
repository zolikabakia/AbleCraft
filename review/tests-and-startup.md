# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 83. The "sounds the same with threads" tests can pass without testing anything (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca` (part 7 of the full `src/` review)

`src/engine.rs:7753` (`sharing_tracks_out_sounds_the_same`) and `:7816`
(`groups_sidechains_and_routing_share_out_and_sound_the_same`) write the global `perf::THREADS` and
read the global `perf::PARALLEL_BLOCKS` while cargo runs tests in parallel; `perf::threads()` is
read on every render (`:2616`), and `Prefs::load()` (reached from `als.rs` and `library.rs` code)
also writes THREADS, REST and FLUSH_DENORMALS from the machine's real settings, because no test
sets ABLECRAFT_HOME. One test's "1 thread" render can run with 8 threads, so a parallel render is
compared with another parallel render and a threading bug goes unseen; or it fails for no reason.

**Fix:** pass the thread count into the `Rt` (or hold a test-wide lock around these globals), count
parallel blocks on the `Rt`, and set ABLECRAFT_HOME to a temporary folder for the test run.

### - [ ] 84. `new_devices_are_made_outside_the_lock` fails at random (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/engine.rs:7160`: it compares the process-wide `PREPARED_USED` counter before and after its own
`sync_song` calls, but any other test syncing a Set with new devices at the same time adds to it
(`:3795`), and `assert_eq!` fails although nothing is wrong.

**Fix:** count on the `Rt`, or have `sync_song` return how many ready-made devices it used.

### - [ ] 85. The Network Sync test depends on timing (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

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

### - [ ] 87. A second launch drops `--control` and `--arrangement` (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:262`: when AbleCraft is already running, a new launch hands over only the Set paths
and quits with exit code 0. `ablecraft --control 0 song.ablecraft` from a script then never opens
a control port, and the script waits or fails to connect.

**Fix:** skip the single-instance hand-off when `--control` is given (as for `--screenshot`), or
pass those options along with the paths.

### - [ ] 88. `--export` can export the demo song instead and still report success (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-06 00:48 UTC, still present (`src/main.rs:147`, review of the fix rounds 90-100)

`src/main.rs:128`: the Set path is used only if it comes before `--export`, and a Set that fails to
open quietly becomes the demo song (`load_set(p).unwrap_or_else(|_| model::demo_song())`). Every
command-line mode also returns success on failure. `ablecraft --export out.wav mysong.ablecraft`
writes the demo song; `ablecraft broken.ablecraft --export out.wav` prints "exported 12.3 s" of the
demo song; both exit with 0.

**Fix:** read all the arguments before acting, report a load error, and exit with a non-zero code
whenever export, docs, make-demo or make-demo3 fails.

### - [ ] 89. The device golden test checks nothing for 19 of its runs (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/golden.rs:151` (`every_device_sounds_as_recorded`): in `tests/golden/devices.json` the runs for
sampler, multi_sampler, drum_kit, drum_sampler, drum_synth, grain_cloud, grain_player, cycle_blend
and ext_inst (default and moved), and tuner@moved, are all exactly zero: the sample instruments get
no sample, and drum_synth gets C3, which it doesn't play. A change to how they sound still passes.

**Fix:** load a fixed generated sample into the sample-based instruments, play a note the drum
instruments use (such as 36), and make recording fail when an instrument's run is all silent.

### - [ ] 90. The worst findings (#1, #17, #34, #55) have no test (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present, and more High findings have no test: #26 and #27 (extreme packet values), #36 (network paths), #44 (Convolution rebuild), #54 (Main and return lanes in time edits) and #86 (renderer start failure) (second pass of part 7)

No test runs a device that panics on a worker (#1); no engine test turns the arrangement loop on
and checks a note on the loop start on every pass (#17); the `.als` tests open only valid loop
values, not -1e308 or -inf (#34); and the `relink_missing` test (`src/model.rs:4243`) and the
`reload_audio` path have no take-lane clip or racked Simpler (#55). The whole suite is green with
all four bugs in the code, and a fix could break again unnoticed.

**Fix:** add each finding's test together with its fix, failing before the fix and passing after.

### - [ ] 91. Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/golden.rs:140`: the golden tests check `var_os(..).is_some()`, so `ABLECRAFT_WRITE_GOLDEN=0`
or an empty value also rewrites `tests/golden/*.json` from the current code and passes. A changed
sound is then recorded as correct and committed.

**Fix:** re-record only when the value is exactly `1`, and warn (or fail on CI) when recording.

### - [ ] 92. Command-line typos are read as Set names (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:242`: any unknown argument becomes a Set to open, including a typo such as
`--screenshoot` or the `-psn_0_…` argument older macOS adds on a Finder launch; `--screenshot` with
no value is ignored. Logging also starts before the arguments are read, so every `--version`,
`--help`, `--mcp-stdio` or `--export` run rotates the logs and can push a crashed GUI run's log out.

**Fix:** reject unknown arguments that start with `-` (exit 2 with the usage), require a value for
`--screenshot`, and start the file log only for the GUI and long-running modes.

### - [ ] 93. The codec and export tests only check the left channel (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/codec_tests.rs:73` and `:97`, and `src/engine.rs:6414`, never look at channel 1, so a writer
that swaps or duplicates channels passes.

**Fix:** put a different signal in each channel and check both.

### - [ ] 94. A test opens the machine's real audio devices (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`src/engine.rs:5407` (`missing_audio_devices_are_reported`) opens the real output and input, so
what it does depends on the machine it runs on.

**Fix:** test the reporting with a stand-in device list, not the real hardware.

### - [ ] 95. The benchmark sends note-offs on the wrong channel (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/bench.rs:266` sends the note-off on channel 0 and the note-on on channel 1, so voices can pile
up and the profile measures more voices than intended.

**Fix:** send both on the same channel.

### - [ ] 96. A missing icon file builds the Windows exe without its icon, silently (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:47 UTC, commit `98281ca`

`build.rs`: if `assets/icon/ablecraft.res` is missing, the exe is built without its icon and no
warning is printed. The rest of `build.rs` (paths, platform checks) is fine.

**Fix:** print `cargo:warning=` when the file is missing, or fail the release build.

### - [ ] 180. The sound comparisons in tests miss NaN (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 7)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/golden.rs:134` (`difference`), the codec tests' `worst` (`src/codec_tests.rs:53`, `:73`) and the
two "sounds the same with threads" tests (`src/engine.rs:7769`, `:7834`) fold with `f32::max`,
which drops NaN, so an export or render that turns NaN still passes.

**Fix:** fail first if any value is not finite, or count NaN as an infinite difference.

### - [ ] 181. 68 device golden runs are just the input passed through (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/golden.rs:74`: effects get only audio, so every MIDI effect and modulator, plus rack and
`ext_fx`, only pass the input along; the moved runs of Beat Repeat, Expander/Gate, Surround Panner
and Spectrum equal the input too. A change that breaks Beat Repeat still passes. Separate from #89
(all-zero runs).

**Fix:** list the devices with no sound of their own and leave them out of the count; fail
recording when a sound device's run equals the input; give Beat Repeat and the gate settings that
make them act.

### - [ ] 182. The device golden test skips devices missing from the recording (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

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

### - [ ] 184. The edit fuzz copies #56's bug and cannot see that kind of damage (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/stress.rs:217` removes a return's send with `truncate` (dropping the last, not the removed one)
and edits the model directly, not through the app's paths; `check()` only compares counts, so
`--stress` reports "No problems" with #54 and #56 in the code.

**Fix:** delete returns with the app's routine, and extend `check()` to unique device ids (racks
included), finite tempo and volumes, and Send lanes that point at a return that exists.

### - [ ] 185. Command-line options take the next option as their value (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:127`: `--export`, `--docs`, `--mcp`, `--make-demo`, `--make-demo3` and the report files
of `--stress`, `--profile` and `--bench` take the next argument even when it is an option:
`ablecraft --export --demo3` writes the demo song to a file named "--demo3".

**Fix:** treat a next argument starting with `-` as no value, or exit 2 with the usage (with #92).

### - [ ] 186. `--stress` and `--profile` hide write errors and problems (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:208`: they ignore a report that can't be written (`let _ = fs::write`), and `--stress`
exits 0 even when its fuzz found a problem.

**Fix:** report write errors as `--bench` does, and exit non-zero on a problem.

### - [ ] 187. With several Sets on the command line, only the last opens (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:19 UTC, still present (targeted review of the main interface views)

`src/main.rs:242`: each Set argument overwrites the one before, so opening two files from a file
manager opens one, without a word.

**Fix:** collect the paths and hand them all over, or open the first and warn about the rest.

### - [ ] 188. An unknown ABLECRAFT_GRAPHICS value quietly means OpenGL (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:281`: anything but exactly `wgpu` (`WGPU`, `vulkan`, a typo) picks OpenGL, so the
setting seems to do nothing.

**Fix:** match without case, accept the documented names, and warn about unknown values.

### - [ ] 189. The benchmark report says "best of three" but runs five (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/bench.rs:217` writes "best of three" while the rounds run `0..5` (`:154`).

**Fix:** build the text from the round count.

### - [ ] 190. The codec tests leave their files in the temp folder (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/codec_tests.rs:8`: every test run leaves a new `ablecraft-codec-<pid>` folder of audio files.

**Fix:** remove the files and folder after reading them back, or use a self-cleaning temp folder.

### - [ ] 191. A test helper returns a constant that looks like a measurement (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/engine.rs:5839`: `quiet_after` in `play_test_no_note_hangs` returns `(peak, 0.0)`; the second
value is always 0.0 and every caller ignores it.

**Fix:** return only the peak.

### - [ ] 229. Any window error switches the Graphics setting back to OpenGL (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:00 UTC, commit `f42c86a` (review of the fixes in pull request #7)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:307` (the fix for #86) resets the setting on any `Err` from eframe, and also when wgpu was chosen by `ABLECRAFT_GRAPHICS` rather than the setting. An event-loop error unrelated to wgpu changes the person's DirectX choice without asking. The block also sits between the comment about releasing VST3 factories and the code it describes.

**Fix:** reset only for renderer start-up errors, and only when the setting chose wgpu; move the block above that comment.

### - [ ] 298. The edit fuzz never plays most of the Sets it makes (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/stress.rs:315`: slot clips are never launched and the arrangement moves 256 frames every 4 steps, so the 600-step test renders about 0.8 s: clips at beats 2–63 and every session clip's notes are never played, and a clip that makes NaN or panics passes `random_edits_keep_the_set_whole`.

**Fix:** launch some filled slots (or a scene) and jump `rt.beat` to the placed clips, or render longer, before checking `rt.out`.

### - [ ] 299. The stress report's "Wait now" column times a sync with nothing to do (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/stress.rs:352`: each round applies the change with `rt.sync(&s)`, then times `rt.sync_with(&s, copy)` on the same, already-synced Set, so the report compares a real edit with a no-op.

**Fix:** change the Set before each timed call so both columns measure a real edit.

### - [ ] 300. `--export` writes only the loop when the Set was saved with the loop on (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:140` picks the range from `song.loop_on` and offers no option for the whole song: a 3-minute Set saved with a 4-bar loop on exports 7.5 s.

**Fix:** export the whole arrangement by default and add `--loop`, or at least print the range exported.

### - [ ] 301. `--export` writes WAV data under any unknown extension (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/main.rs:138`: `from_key(e).unwrap_or(ExportFormat::Wav)` turns `mix.mp4` or a typo like `mix.flc` into a WAV with that name and exits 0.

**Fix:** exit with an error listing the accepted extensions, or add `.wav` and say so.

### - [ ] 302. The stacked stress Set is not mixed as its comment says (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/stress.rs:43`: only the added copies are turned down, and the kept volume automation sets the fader anyway, so with `demo_song3`'s fade lanes all 64 copies play at full level and the capacity test renders a heavily clipped mix.

**Fix:** turn down every copy, and scale or remove the copied volume lanes.

### - [ ] 303. `--profile` lists the External Instrument stand-in as a real device (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/bench.rs:288` leaves out `ext_fx` but not `ext_inst`, both `fx4::Modulator` stubs (`src/fx.rs:1418`), so it shows an instrument costing ~0 ns.

**Fix:** skip every `ext_` id, as `stress::edit_fuzz` does.

### - [ ] 304. Re-recording the demo Set golden file fails without `tests/golden/` (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 7, third pass)
- **Re-checked:** 2026-12-05 14:26 UTC, still present (targeted review of part 7)

`src/golden.rs:202`: `the_demo_set_renders_as_recorded` writes without creating the folder; if it runs before the device test, `ABLECRAFT_WRITE_GOLDEN=1` panics with "No such file or directory".

**Fix:** call `create_dir_all` on the parent first, as `every_device_sounds_as_recorded` does.

### - [x] 340. The edit fuzz still uses `fix()` where the app now uses `sanitize()` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The fuzz calls `sanitize` after each edit and after reading the saved text back.

`src/stress.rs:308`: after each edit and on the save round trip (line 325) the fuzz calls `fix()`, but the app now runs `sanitize()` after edits and `load_set` runs it on load. Example: a fuzz edit that leaves an out-of-order envelope point or a huge note passes through `fix()` untouched, so the fuzz checks and renders a Set the app would have cleaned, and the round trip no longer matches `load_set`.

**Fix:** call `sanitize()` where the app does: after each edit and after re-reading the saved text.

### - [ ] 398. The every-control test silently skips any device whose two renders differ (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)

`src/fx_sweep.rs:156`: when `differs(&base, &again)` is true the device is skipped with `continue` and no message, so a device that turns nondeterministic (a clock-seeded noise source, builder-thread timing) drops out with all its controls unchecked while the test still passes.

**Fix:** record skipped devices and fail (or at least list them) unless they are on an explicit allow-list.

### - [x] 439. The command-line modes can hang on exit after loading a hosted plug-in (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. `--export`, `--mcp`, `--make-demo`, `--make-demo3`, `--stress`, `--profile` and `--bench` end through `plugins::finish`, which releases the hosts and ends without the DLL detach when a plug-in was loaded.

`src/main.rs:150`: `--export`, `--mcp`, `--stress`, `--profile` and `--bench` return (or `exit`) before `plugins::shutdown_hosting()` / `finish_without_teardown()`, which the comment at :305 says are needed because some plug-ins deadlock in their DLL detach code. `ablecraft song.ablecraft --export out.wav` on a Set with such a VST3 renders the file and then never exits.

**Fix:** run the same shutdown, and `finish_without_teardown` when `hosted_loaded()`, before every early return.

### - [ ] 447. The command tests pass for ids that have no handler (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)

`src/command_run.rs:397`: `every_ctrl_or_alt_command_runs` searches all of `command_run.rs`, its own test cases included, so an id named in `keys_reach_their_commands` (`create.take_lane`, `edit.insert_silence`, …) passes with its `run_command` arm deleted; `the_menus_take_their_shortcuts_from_the_catalog` (`src/commands.rs:250`) counts calls rather than checking each id.

**Fix:** search only the text before `#[cfg(test)]`, and check each menu-bar id one by one.

### - [ ] 452. The capacity test and benchmark start mid-song without chasing the notes already sounding (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)

`src/stress.rs:63`: `realtime_factor` sets `rt.beat` and `rt.playing = true` directly instead of `Rt::locate()`/`Rt::play()`, so `chase_pending` is never set and `clock` stays at 0; `bench::render_secs` (`src/bench.rs:87`–88) and `edit_fuzz` (`src/stress.rs:284`) start the same way. Rendering from beat 256 of demo_song3 skips the pad and keys chords begun earlier, so "the drop, every track busy" runs fewer voices and the times-real-time figure is too optimistic.

**Fix:** call `rt.locate(from_beat)` and then `rt.play()` instead of writing the fields.

### - [ ] 453. The edit fuzz's check passes notes with zero or negative lengths and clips with a NaN offset (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)

`src/stress.rs:111`: `check()` tests only that `start`/`len` are finite and `pitch > 127` (never true for a `u8`), so a note with `len = -0.5` or a negative start, or an ArrClip with a NaN `offset` or fades, still reports **No problems**. Related to #184, whose fix list does not name these.

**Fix:** require `len > 0`, `start >= 0` and a finite `offset` and fades in `ArrClip`, and drop the `pitch > 127` test.

### - [ ] 454. The giant-Set report says it reopened whole after comparing only the track count (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)

`src/stress.rs:438`: `copy.tracks.len() == g.tracks.len()` is always true, so a save/open that loses clips, notes or scenes still prints "It opened whole."

**Fix:** compare `serde_json::to_string(&back)` with `text`, or at least the clip and note counts, as `edit_fuzz` does.

### - [ ] 455. The benchmark reports a device it could not create as costing nothing (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)

`src/bench.rs:116`: `effect_ns` and `device_ns` (`:254`) return `0.0` when `fx::create` gives None, so a renamed or removed id shows `0.0 | 0.0 | 0.00x` in the effects table and ranks as free in `--profile`.

**Fix:** return `Option<f64>` and leave the row out, or mark it "not measured".

### - [ ] 456. The golden comparison measures every difference against the loudest value of both channels (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:26 UTC, commit `db0b913` (targeted review of part 7: `golden`, `stress`, `codec_tests`, `bench`)

`src/golden.rs:133`: a change limited to a quiet channel, or to the tail after the note-off, can stay under 2e-4 (1e-3 for the demo Set) of the peak; a reverb tail about 80 dB below the click can vanish and `every_device_sounds_as_recorded` still passes.

**Fix:** compare each channel (or each block's RMS) against its own level, or add a per-block limit in dB.
