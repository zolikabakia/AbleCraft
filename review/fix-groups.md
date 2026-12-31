# Fix groups

The open findings of [`ISSUES(136).md`](../ISSUES(136).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-31 00:54 UTC: every finding of `ISSUES(136).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (5 High, 9 Medium, 5 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

- #12 (High - fixed, not yet verified): Recording is silent in the macOS builds
- #305 (High - fixed, not yet verified): The macOS build is likely to refuse third-party plug-ins
- #103 (High): The macOS builds are not notarized, so macOS blocks them
- #16 (Medium): The Windows program is not signed, so SmartScreen warns about it
- #342 (Medium - fixed, not yet verified): Installing a newer version gives no update prompt, and the install location is not remembered
- #689 (Medium - fixed, not yet verified): A Linux update can delete the program it has just installed when two paths name the same folder
- #692 (Low - fixed, not yet verified): Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older
- #559 (Medium - fixed, not yet verified): Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it)
- #558 (Medium - fixed, not yet verified): The Windows installer won't build for a pre-release version
- #428 (Medium - fixed, not yet verified): On macOS, double-clicking a .ablecraft or .als file does not open it
- #567 (Low - fixed, not yet verified): A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged'
- #563 (Low - fixed, not yet verified): The installers call a move between a release and its pre-release an update the wrong way round
- #1184 (High - fixed, not yet verified): Uninstalling on Windows can delete every script the person wrote and saved, without saying so
- #1187 (Medium - fixed, not yet verified): Changing the install folder during a Windows update leaves the old AbleCraft behind for good
- #1188 (Medium - fixed, not yet verified): Uninstalling on Windows while AbleCraft is open leaves the program behind and can bring the settings back
- #1305 (High - fixed, not yet verified): Uninstalling on Windows can delete the script the person was still writing, although the question says their scripts are not touched
- #1307 (Low - fixed, not yet verified): Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word
- #1308 (Low - fixed, not yet verified): After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone
- #1400 (Medium - fixed, not yet verified): The Linux packages can carry a version that the program inside doesn't have

## 46. Imported and collected files (1 High)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (2 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #1397 (Low - fixed, not yet verified): Several Sets named on the command line: all but the first are dropped without a word when the program starts beside another copy (`--arrangement`, `--control`) or with `ABLECRAFT_MULTI` set

## 33. Plug-in hosting (2 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #183 (Low - fixed in part): After a plug-in was loaded, a window error is lost and the exit code is 0
- #727 (Medium - fixed, not yet verified): The fix for the window going black after a plug-in editor opens or closes works only on Windows
- #788 (Medium - fixed, not yet verified): On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own (#727's fix)

## 6. Interface details (1 Medium, 3 Low)

**Shared fix:** Small per-widget fixes.

- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #1375 (Medium - fixed, not yet verified): A track the person named themselves can be renamed when something is dropped on it

## 1. CI workflows (2 Medium, 2 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #1398 (Medium - fixed, not yet verified): When a GitHub build fails on a compile error, the "Errors" annotation leaves out the error itself and its file and line
- #1399 (Medium - fixed, not yet verified): A kept build can be reused on a runner image with a different compiler or SDK, although the header says the system image is in the cache's name

## 5. Audio thread: allocations, locks, thread starts and panics (1 Medium)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback

## 37. MCP and scripting: permissions and paths (1 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source

## 31. MIDI devices (1 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none

## 40. Desktop registration and single instance (2 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)
- #1356 (Low - fixed, not yet verified): On Windows, opening a Set from Explorer while the program runs may leave its window behind the others

## 64. Script window (1 Low)

**Shared fix:** one sandboxed script engine behind both the window and the assistant's tools: one undo step, a trial run, limits

- #1045 (Low - fixed, not yet verified): a Script window where the person and the AI write and run the same scripts

## 70. Audio devices that go away or change (4 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged
- #1334 (Medium - fixed, not yet verified): On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's
- #1335 (Medium - fixed, not yet verified): On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format

## 76. Plug-in hosting (1 Medium)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes

## 89. Release publishing (1 Medium, 2 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1306 (Medium - fixed, not yet verified): The Rust cache holds nothing, so every CI job compiles all dependencies from scratch
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open

## 94. The time ruler and its tests (6 Medium, 2 Low)

**Shared fix:** Bar lines and bar numbers come from the ruler; each rule has a test that fails without it.

- #1320 (Medium - fixed, not yet verified): After a time signature change the control bar's song position and loop start fields count every bar as long as the first one, so they show and set other bars than the ruler
- #1323 (Low - fixed, not yet verified): No test covers the rule that keeps bar lines and steps "no nearer than a sixteenth" in GridLines::apart
- #1341 (Medium - fixed, not yet verified): After a time signature change, every MCP bar number is wrong: assistants place clips, move the playhead and read positions at other bars than the ruler shows. apply_transport and live_state (lines 1261-1265), and in src/mcp.rs info (335, 349-352), add_clip (510-528) and set_clip_notes (752), all use the first signature's bar_len() and ignore sig_changes
- #1376 (Medium - fixed, not yet verified): The count-in has the wrong length and accents when the marker is after a time signature change
- #1377 (Medium - fixed, not yet verified): Capture MIDI can put a phrase off the downbeat in a Set with a time signature change
- #1378 (Medium - fixed, not yet verified): The Arrangement's time ruler shows wrong minutes and seconds in a Set with tempo automation
- #1379 (Medium - fixed, not yet verified): An Arrangement clip whose loop or start marker is not at 0 is drawn with other notes or audio than it plays
- #1381 (Low - fixed, not yet verified): The track status display shows a wrong pass count and pie for a looping clip whose loop or start marker is not at 0

## 95. Tests that fail by chance or only on GitHub (1 High, 1 Low)

**Shared fix:** A test depends on nothing but what it sets itself.

- #1321 (Low - fixed, not yet verified): The test note_copy_drag_tests::a_copy_drag_back_to_its_start_leaves_no_copies failed once in the whole suite with a Linux build running beside it, and could not be made to fail again (two more whole runs, 40 runs alone, 480 runs 40 at a time)
- #1322 (High - fixed, not yet verified): The test a_kept_build_spares_vendor_and_never_ablecraft fails on every GitHub test job

## 65. Renders for freeze, bounce, export and consolidate (1 High, 2 Medium)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1324 (High - fixed, not yet verified): Exporting stems while any return is soloed gives silent files
- #1337 (Medium - fixed, not yet verified): In a 5.1 Set, freezing, bouncing or consolidating a track with a Surround Panner bakes its place in the room into a stereo file
- #1374 (Medium - fixed, not yet verified): After Bounce Track in Place on a MIDI track with take lanes, clicking a take lane can silence part of the track

## 81. Filters, gain and tuning in devices (3 Medium, 1 Low)

**Shared fix:** Account for loop delay and gain.

- #1325 (Medium - fixed, not yet verified): Every render, and every newly loaded device, still starts devices on craft-libs effects at their default settings and glides to the Set's values (#968 again)
- #1339 (Low - fixed, not yet verified): Switching Channel EQ's Low Cut on or off can click
- #1360 (Medium - fixed, not yet verified): The Pedal's Overdrive type breaks up into thin, octave-up spikes on loud sounds at high Gain
- #1361 (Medium - fixed, not yet verified): A Duo Synth Shaped engine loses its fundamental and jumps an octave up while Shape moves from saw to square

## 66. Session launch, stop and recording state (2 Medium)

**Shared fix:** Launches, stops and Set changes finish what is running first.

- #1326 (Medium - fixed, not yet verified): After the playhead is moved while playing, clips launched with 1 Beat, 1/2 or finer quantization start off the beat
- #1327 (Medium - fixed, not yet verified): Giving a clip that has been playing for a while a follow action, or switching Follow Actions on, makes the track race through its clips, and a one-shot clip in the chain silences it

## 68. Notes and controllers in the engine (4 Medium, 1 Low)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1328 (Medium - fixed, not yet verified): MPE Control does nothing for the instruments that take per-note expression, which are the ones it is meant for
- #1330 (Medium - fixed, not yet verified): Playing a hardware synth through a track sends only the notes: the keyboard's pitch bend, mod wheel, sustain pedal and pressure never reach it
- #1331 (Medium - fixed, not yet verified): With Chase MIDI Notes on, a long note that began before the arrangement loop is heard on the first pass only
- #1332 (Low - fixed, not yet verified): Starting or jumping into the middle of a note with a Chance below 100 % always plays it, even at 0 %
- #1365 (Medium - fixed, not yet verified): Notes can keep sounding after a controller sends Reset All Controllers with the sustain pedal down

## 71. Per-block work and modulation (1 Medium, 1 Low)

**Shared fix:** No allocation per block.

- #1329 (Medium - fixed, not yet verified): A device control moved by a session clip's envelope stays where the envelope left it after the clip stops, then jumps back at the next unrelated edit
- #1357 (Low - fixed, not yet verified): Showing a frozen track copies all its devices every frame

## 69. MIDI clock, metronome and position (3 Low)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1333 (Low - fixed, not yet verified): Hardware that follows AbleCraft's MIDI clock is never told to stop when the output comes back at another sample rate during playback
- #1336 (Low - fixed, not yet verified): Unticking a port's Sync box, or switching the audio engine off, while playing leaves the hardware on that port without a MIDI Stop
- #1338 (Low - fixed, not yet verified): A count-in from the Set's start clicks every beat with the weak sound, so its bar's first beat isn't marked

## 91. Recording keeps the take (2 High, 1 Medium)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1340 (Medium - fixed, not yet verified): An assistant's open_set that fails still ends the recording the person is making. mcp_one_call calls finish_recording() as soon as the tool is named new_set, load_demo or open_set, before the server has checked that the file exists or can be read
- #1370 (High - fixed, not yet verified): MIDI notes played during the count-in are recorded into the song, although recording should only start at the marker (audio takes skip the count-in)
- #1394 (High - fixed, not yet verified): Settings > Audio > Turn audio off closes the engine directly, without finishing a running recording, stopping playback or releasing MIDI notes

## 73. Tool arguments (1 Medium)

**Shared fix:** One argument check on every path, nested values too.

- #1342 (Medium - fixed, not yet verified): set_info tells an assistant that a Set in any scale other than Minor is "major". info() writes minor for scale index 1 and major for everything else, but SCALES also has Dorian, Phrygian, Harmonic Minor, the pentatonics and more

## 82. Voices, tails and state in devices (2 Medium)

**Shared fix:** Release and level followers behave as their settings say.

- #1343 (Medium - fixed, not yet verified): A warped zone loses its attack: the first thing heard is the sample 30 ms in
- #1366 (Medium - fixed, not yet verified): Cycle Blend goes silent when the chosen sample has no usable cycles, even though the other sample would play

## 96. Live Sets, racks and presets come in whole (7 Medium)

**Shared fix:** Read what the file holds in every layout it uses, and name in the notes what is left out.

- #1344 (Medium - fixed, not yet verified): Key splits and velocity layers of a Live instrument rack are lost: every chain plays on every key
- #1345 (Medium - fixed, not yet verified): A Live rack preset (.adg) may load as an empty rack without a word
- #1346 (Medium - fixed, not yet verified): A pad of an imported Live drum rack can get the wrong file as its sample
- #1347 (Medium - fixed, not yet verified): A Sampler with many samples opens from a Live Set as one sample stretched over the whole keyboard, and nothing says so
- #1348 (Medium - fixed, not yet verified): A Live drum rack's pad levels are lost: a pad's own chain volume, pan, mute and solo aren't read
- #1358 (Medium - fixed, not yet verified): A Live single-device preset (.adv) may never load
- #1391 (Medium - fixed, not yet verified): Consolidate Time to New Scene leaves frozen tracks out of the new scene without saying so

## 79. Files keep everything and say what is missing (1 High, 3 Medium, 3 Low)

**Shared fix:** Keep the path of what is missing and name what is left out.

- #1349 (High - fixed, not yet verified): Autosave can be off for a whole run without the user knowing
- #1352 (Low - fixed, not yet verified): Many Scala tuning files are refused as not being text
- #1353 (Medium - fixed, not yet verified): "Save as Default Preset" on a hosted plug-in can't work on Windows
- #1354 (Low - fixed, not yet verified): An older device preset whose sample is on a network path loses that path for good
- #1359 (Low - fixed, not yet verified): A sample chosen in a Load dialog can land in another Set's device
- #1390 (Medium - fixed, not yet verified): Importing a huge file named .mid reads all of it into memory on the window's thread before anything checks it
- #1396 (Medium - fixed, not yet verified): `--export` of a Set whose samples can't be found writes a file with those tracks silent, says "exported ..." and ends with exit code 0

## 80. Audio to notes, grooves and tempo lanes (2 Medium, 1 Low)

**Shared fix:** Use the clip as it is heard.

- #1350 (Medium - fixed, not yet verified): Stem separation puts half of a wide, steady sound into Drums
- #1351 (Low - fixed, not yet verified): Convert Melody or Harmony writes the wrong pitches for a clip in Repitch warp mode
- #1369 (Medium - fixed, not yet verified): Chop repeats a note's whole pitch bend, slide or pressure curve in every part instead of cutting it up

## 78. SFZ and SoundFont playback rules (1 Low)

**Shared fix:** Read the opcodes as the format says.

- #1355 (Low - fixed, not yet verified): Some SFZ instruments sound a pedal noise on every key

## 97. Effects: held sound, tails and stereo (4 Medium, 1 Low)

**Shared fix:** What is held or still ringing is neither changed nor cut short, and both sides are treated alike.

- #1362 (Medium - fixed, not yet verified): Freeze on the Tempo Echo and the Dual Reverb dulls and fades the held sound, although the reverb's help says it "holds the tail forever"
- #1363 (Low - fixed, not yet verified): The Dual Reverb leans to the left and smears when Predelay is long
- #1364 (Medium - fixed, not yet verified): Stutter Repeat does nothing audible when Gate is no longer than Grid
- #1367 (Medium - fixed, not yet verified): Turning or automating Decay, Predelay or the cuts on the Convolution Reverb clicks while it is ringing
- #1368 (Medium - fixed, not yet verified): The Auto Filter's Comb type can lose its ringing after a short hit, and play it later under the next sound

## 99. Commands act on what is shown and picked (1 High, 5 Medium, 3 Low)

**Shared fix:** One check for what a command works on; no Undo step when nothing changes.

- #1371 (High - fixed, not yet verified): Ctrl+X can silently delete notes that are not on screen instead of cutting the picked clip
- #1372 (Medium - fixed, not yet verified): "Duplicate" in a note's right-click menu duplicates the whole clip, not the picked notes
- #1373 (Medium - fixed, not yet verified): An Arrangement clip pasted into a Session slot loses its cut: it plays from the clip's beginning and at its full length
- #1380 (Medium - fixed, not yet verified): A clip envelope on a device inside a rack cannot be shown, edited or cleared by itself
- #1382 (Low - fixed, not yet verified): A mapped knob or fader that sends the value already set still makes an empty Undo step and clears Redo
- #1383 (Medium - fixed, not yet verified): Some clip commands change an Arrangement clip that is not on screen while the Session View shows
- #1385 (Low - fixed, not yet verified): The 'larger quantization' command makes the launch quantization smaller when it is at 8 Bars, and it can never reach 8 Bars
- #1392 (Low - fixed, not yet verified): Pressing Ctrl+L again on a time or clip that is already looped adds an empty undo step and clears Redo
- #1393 (Medium - fixed, not yet verified): Dragging a whole velocity zone against the left edge of the rack's zone editor makes it narrower on every frame until it collapses

## 83. Song model checks and references (4 Medium)

**Shared fix:** Range-check what files hold; scale every beat a clip stores.

- #1384 (Medium - fixed, not yet verified): Cutting an Arrangement clip less than a sixteenth of a beat from its edge leaves two clips playing over each other
- #1386 (Medium - fixed, not yet verified): A MIDI track sent to an external port whose name has a hyphen can also play into one of the Set's own tracks
- #1388 (Medium - fixed, not yet verified): A damaged or hostile Set file can send huge pitch bends to per-note instruments
- #1389 (Medium - fixed, not yet verified): `sanitize` never checks the Min and Max of key and MIDI mappings, so a Set file can put NaN into a track's volume, pan or send

## 85. Note, envelope and marker editing (2 Medium)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1387 (Medium - fixed, not yet verified): Splitting a note exactly on a step in its expression gives the right half the wrong curve
- #1395 (Medium - fixed, not yet verified): Stretch x2 or /2 on selected notes moves them to another place in the clip instead of stretching them where they are

## 90. Copies and stranded comments (13 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1401 (Low - fixed, not yet verified): The doc comment on port() describes the struct Out below it
- #1402 (Low - fixed, not yet verified): In tidy_track, the new loop over a zone's gain, tune, pan and track (3605-3611) writes out the body of held32 (3509-3515), which is in scope and is used a few lines below for pad_mix and the chains (3622-3632)
- #1403 (Low - fixed, not yet verified): The new volume_norm (825) and pan_norm (830) give names to formulas that are still written out elsewhere
- #1404 (Low - fixed, not yet verified): keep_leaving_patches adds another hand-written read-only walk through rack chains and kit returns (5033-5042)
- #1405 (Low - fixed, not yet verified): The Auto Pan display works out the bar length at the playhead from sig_at (733 and 735: `num as f64 * 4.0 / den.max(1) as f64`), although Song::bar_info (model.rs:3361) already returns the length of the bar a beat falls in, with the same 1e-9 tolerance at a signature change
- #1406 (Low - fixed, not yet verified): The lowest and highest pitch of the picked notes is folded by the same expression in three places: clippanel.rs:867 (new, Pitch box), detail.rs:2579 (new, note drag) and detail.rs:2759 (arrow keys): `fold((127, 0), /(l, h), n/ (l.min(n.pitch as i32), h.max(n.pitch as i32)))`
- #1407 (Low - fixed, not yet verified): The new test dropping_several_files_keeps_them_all declares `struct Dropped(PathBuf)` with its egui::DroppedFile impl (13446-13456), line for line the one inside a_dropped_set_asks_before_it_opens (12520-12530)
- #1408 (Low - fixed, not yet verified): overflow_tests gained the helpers shown() (940-956) and reach() (963-972), but the older test in the same module still writes both out. a_twelve_chain_rack_lets_the_last_chain_and_device_be_picked builds and draws the same rack on an Audio track in a 1600x300 harness (894-911) and has two click-the-arrow-until-drawn loops. an_extracted_chain_stays_off_or_soloed (new, 862-872) and the new Auto Pan test in devview.rs (794-802) repeat the same 'devices on the track, select it, Devices panel, harness, two frames' set-up
- #1409 (Low - fixed, not yet verified): clip() (32-36) and set() (39-51) repeat clip() and set() of engine.rs's cycle14_tests (11207-11211 and 11214-11225): the same note literal, and the same 120 BPM Set with n duo_synth MIDI tracks
- #1410 (Low - fixed, not yet verified): The latest run wrote the primary-button event by hand 7 more times: ride.rs:266, arrange.rs:3909 and 4023, clippanel.rs:1524 and 1652, rackview.rs:1015 and 1048
- #1411 (Low - fixed, not yet verified): Three clip panel tests write out the same way of showing an Arrangement clip in a 1500x1400 harness: 1507-1515 (new, #1255), 1642-1650 (new, #1293) and 1684-1692 (new, #1299): finish_edit, sel.set_clip(Arr(t, i)), detail = Clip, show_detail = true, Harness::new(1500.0, 1400.0), then the detail view drawn
- #1412 (Low - fixed, not yet verified): Two tests append a smpl chunk to a WAV file and correct its RIFF length with the same lines: 795 and 802-807 (a_wavs_own_loop_is_played) and 859 and 862-867 (new, a_samples_own_root_and_the_key_tracking_are_heard)
- #1413 (Low - fixed, not yet verified): One line looks up `crate::fx::info("stereo_utility").unwrap().params[0]` four times to choose the control's other end, after line 265 has looked it up already
