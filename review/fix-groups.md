# Fix groups

The open findings of [`ISSUES(124).md`](../ISSUES(124).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-31 04:36 UTC: every finding of `ISSUES(124).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (5 High, 8 Medium, 5 Low)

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

## 46. Imported and collected files (1 High)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (1 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log

## 33. Plug-in hosting (2 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #183 (Low - fixed in part): After a plug-in was loaded, a window error is lost and the exit code is 0
- #727 (Medium - fixed, not yet verified): The fix for the window going black after a plug-in editor opens or closes works only on Windows
- #788 (Medium - fixed, not yet verified): On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own (#727's fix)

## 6. Interface details (3 Low)

**Shared fix:** Small per-widget fixes.

- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note

## 1. CI workflows (2 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload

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

## 70. Audio devices that go away or change (1 High, 4 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged
- #1334 (Medium - fixed, not yet verified): On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's
- #1335 (Medium - fixed, not yet verified): On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format
- #1422 (High - fixed, not yet verified): On a card opened as 24-bit (the formats added for #1335), a sample at +1.0 is sent out as full negative scale, a loud crack

## 76. Plug-in hosting (1 Medium, 1 Low)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes
- #1419 (Low - fixed, not yet verified): Reset to Defaults on a hosted plug-in with a saved default puts back only the controls it shows, not the patch the default holds since #1353, and says 'already there' when only the patch differs

## 89. Release publishing (2 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open

## 94. The time ruler and its tests (1 Medium, 3 Low)

**Shared fix:** Bar lines and bar numbers come from the ruler; each rule has a test that fails without it.

- #1379 (Medium - fixed, not yet verified): An Arrangement clip whose loop or start marker is not at 0 is drawn with other notes or audio than it plays
- #1414 (Low - fixed, not yet verified): Export Audio's Length row counts every bar as long as the Set's first one and every second at the Set's own tempo, ignoring time signature changes and the tempo lane
- #1415 (Low - fixed, not yet verified): The track status display counts a one-shot session clip's time left at the Set's own tempo, not the tempo it plays at (the tempo lane or a scene's tempo under way)
- #1473 (Low - fixed, not yet verified): A locator set during a count-in at the song's start lands before beat 0, where it can't be seen or reached

## 65. Renders for freeze, bounce, export and consolidate (2 High, 4 Medium, 2 Low)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1416 (Low - fixed, not yet verified): In a 5.1 Set, Bounce to New Track and Paste Bounced Audio put the clip on a track without the Surround Panner, so it comes from the front pair
- #1423 (High - fixed, not yet verified): Freeze or Bounce Track in Place turns a deactivated session clip into silence, and Bounce then replaces the original with it
- #1424 (Medium - fixed, not yet verified): Freezing or bouncing a session clip that doesn't loop cuts it off when its End marker lies past its loop end
- #1426 (Medium - fixed, not yet verified): In a 5.1 Set, a track that takes its sound from Main or Resampling gets nothing from tracks with a Surround Panner
- #1427 (Medium - fixed, not yet verified): A group's exported stem plays the tracks inside it that are muted in the Set
- #1467 (High - fixed, not yet verified): Freezing or bouncing in place a MIDI track whose Monitor is In makes it play the sound card's input
- #1471 (Medium - fixed, not yet verified): Changes made to a Surround Panner while its track is frozen are lost without a word at Unfreeze
- #1472 (Low - fixed, not yet verified): Paste Bounced Audio pastes silence when a MIDI clip's track was frozen after the clip was copied

## 90. Copies and stranded comments (6 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1417 (Low - fixed, not yet verified): The doc comment of with_errors now stands above MIDI_LIMIT: MIDI_LIMIT and with_frozen (#1390, #1391) were put between the comment and its function
- #1488 (Low - fixed, not yet verified): The steps 'draw the view twice, look a widget up by its id, take its centre, click it' are written out in six new places: picks_tests.rs:105-108, 276-280, 302-305 and 311-314, limits_tests.rs:37-40, and app.rs:12990-12993. testui::Harness has click_label for labels but nothing for ids
- #1489 (Low - fixed, not yet verified): The closure `menu` in a_rendered_track_lets_go_of_its_takes (515-526) repeats click_track_menu (app.rs:14789-14798): the same 400x1200 Harness, track_menu view, two frames, click_label with the same message, and run of app.later
- #1490 (Low - fixed, not yet verified): Two new tests build by hand the '120 BPM Set with one duo_synth MIDI track' that cycle14_tests::set(1) (engine.rs:11460) already makes: a_note_from_before_the_loop_sounds_on_every_pass (843-848) and a_chased_note_keeps_its_chance_and_velocity (887-891)
- #1491 (Low - fixed, not yet verified): The new part_at (40-48) is another hand-written measurement of one frequency without a window
- #1492 (Low - fixed, not yet verified): The doc comment 'A middle-button drag never reaches the widgets ... and the pan sees how far the pointer went while it was down' (914-915) stands on the helper ev() (916), which only wraps an event in a RawInput

## 88. Checks that measure or pass on nothing (1 Medium, 1 Low)

**Shared fix:** Tests share no program-wide state.

- #1418 (Low - fixed, not yet verified): The two tests of #1368 say they show the Speaker Cabinet's Far microphone losing its bounce at 96 kHz, but both pass with its tail_samples taken out: the filters ring past the bounce, so the effect was never rested early for any sound one can hear
- #1486 (Medium - fixed, not yet verified): The stress test reports "No problems" for an export full of NaN or infinite samples, or one whose device crashed

## 66. Session launch, stop and recording state (1 Medium)

**Shared fix:** Launches, stops and Set changes finish what is running first.

- #1420 (Medium - fixed, not yet verified): The follow action "Any" is not random: with 2, 4, 5, 8 or 10 clips on a track it picks the clip that is already playing, every time

## 68. Notes and controllers in the engine (2 Medium, 1 Low)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1421 (Medium - fixed, not yet verified): A note still hangs when the key zone of a MIDI effect rack's chain is edited while the key is held, so the fix for #1065 does not work in the app
- #1425 (Medium - fixed, not yet verified): A hosted instrument inside a rack keeps its note sounding for good when the rack is switched off while the note is held
- #1451 (Low - fixed, not yet verified): The Drum Sampler Kit ignores All Sound Off (CC 120) and All Notes Off (CC 123)

## 72. Scripts: limits and isolation (1 High)

**Shared fix:** Count all of a run's time; versions can't be from another run.

- #1428 (High - fixed, not yet verified): A script can crash AbleCraft, and unsaved work is lost

## 99. Commands act on what is shown and picked (5 Medium)

**Shared fix:** One check for what a command works on; no Undo step when nothing changes.

- #1429 (Medium - fixed, not yet verified): An assistant's `select` with only a scene doesn't really pick the scene
- #1469 (Medium - fixed, not yet verified): A key or MIDI mapping to a device's control or on/off switch stops working once the device is grouped into a rack
- #1474 (Medium - fixed, not yet verified): A plain click on one of several Ctrl+clicked Arrangement clips doesn't pick that clip alone, although the comment at line 767 says it does
- #1475 (Medium - fixed, not yet verified): Adding an instrument to a rack chain that already holds devices puts it last: an instrument already there goes silent, and effects already there stop doing anything
- #1476 (Medium - fixed, not yet verified): With a rack's Auto Select on, you can't open another chain by hand: the list jumps back to the chain that last played

## 73. Tool arguments (2 Low)

**Shared fix:** One argument check on every path, nested values too.

- #1430 (Low - fixed, not yet verified): The `launch` tool's "clip" action says "Launched ..." when nothing starts, or when the clip stops
- #1431 (Low - fixed, not yet verified): One message with a huge JSON-RPC batch can freeze the window and use a lot of memory

## 96. Live Sets, racks and presets come in whole (1 High, 7 Medium)

**Shared fix:** Read what the file holds in every layout it uses, and name in the notes what is left out.

- #1432 (High - fixed, not yet verified): A warped clip from a Live Set drifts out of time after its last user-placed warp marker
- #1433 (Medium - fixed, not yet verified): A clip envelope drawn as one flat line in a Live Set is lost, so the clip plays at full level
- #1434 (Medium - fixed, not yet verified): A Simpler (or a Sampler with one sample) from a Live Set plays the whole sample at the wrong pitch when it was cropped, looped or transposed
- #1435 (Medium - fixed, not yet verified): A sample from a library that moved can be replaced by another file of the same name
- #1436 (Medium - fixed, not yet verified): Layered pads of a Live drum rack put their second sample on an unrelated pad
- #1437 (Medium - fixed, not yet verified): Scenes from a Live Set lose their own tempo and time signature without a word
- #1438 (Medium - fixed, not yet verified): Time signature changes along a Live Set's arrangement are dropped, so every bar after the first change is drawn and counted wrongly
- #1439 (Medium - fixed, not yet verified): A tempo-synced Delay from a Live Set opens with AbleCraft's default note lengths instead of its own

## 78. SFZ and SoundFont playback rules (1 Low)

**Shared fix:** Read the opcodes as the format says.

- #1440 (Low - fixed, not yet verified): On Linux, an SFZ made on Windows can load silent or be refused when the letter case of its sample paths differs from the files

## 80. Audio to notes, grooves and tempo lanes (2 Medium, 1 Low)

**Shared fix:** Use the clip as it is heard.

- #1441 (Low - fixed, not yet verified): Convert Drums to MIDI makes notes of one drum that overlap when hits come quickly
- #1455 (Medium - fixed, not yet verified): Consolidate draws wrong clip envelopes for loops whose length isn't exact in binary, such as triplet lengths
- #1456 (Medium - fixed, not yet verified): Slice to New MIDI Track can leave silence at the start of play and on every loop pass

## 79. Files keep everything and say what is missing (1 Medium, 2 Low)

**Shared fix:** Keep the path of what is missing and name what is left out.

- #1442 (Low - fixed, not yet verified): Loading an ordinary SoundFont that has more than one preset says its samples weren't found, although every one loaded
- #1463 (Low - fixed, not yet verified): The Set written by `ablecraft --make-demo` opens without its drum loop unless AbleCraft is started from the same folder
- #1487 (Medium - fixed, not yet verified): `ablecraft --export` says "exported ..." and ends with code 0 when a device crashed during the render and its part is missing from the file

## 98. Musical time in devices and the window kept free (2 Medium)

**Shared fix:** Synced devices take the bar from the transport; long work runs on its own thread.

- #1443 (Medium - fixed, not yet verified): Separate Stems freezes the window while it works on a long recording
- #1448 (Medium - fixed, not yet verified): Synced devices set to 1 Bar or 2 Bars drift against the bar in any time signature but 4/4

## 97. Effects: held sound, tails and stereo (2 Low)

**Shared fix:** What is held or still ringing is neither changed nor cut short, and both sides are treated alike.

- #1444 (Low - fixed, not yet verified): Stutter Repeat skips a whole Interval when sound comes back just after its line following a silence
- #1453 (Low - fixed, not yet verified): Multi Drive's Rectify shape makes a thump whenever the effect starts, even with nothing coming in

## 85. Note, envelope and marker editing (5 Medium, 1 Low)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1445 (Medium - fixed, not yet verified): The Quantize note tool can silence notes near the end of a clip
- #1454 (Medium - fixed, not yet verified): A Groove Pool groove can silence a clip's last or first note on every loop pass
- #1462 (Low - fixed, not yet verified): Duplicate Loop can change how the clip sounds when a note is longer than what is left of the loop
- #1465 (Medium - fixed, not yet verified): A MIDI clip with Loop off and a Start marker past 0 goes silent before its end after its right edge is dragged in the Arrangement
- #1483 (Medium - fixed, not yet verified): Humanize can silence notes at the edges of a clip
- #1484 (Medium - fixed, not yet verified): With Loop off, a clip's Start can be put after its End, and it can't be put in the part past the loop length

## 82. Voices, tails and state in devices (3 Medium, 1 Low)

**Shared fix:** Release and level followers behave as their settings say.

- #1446 (Medium - fixed, not yet verified): Grain Stream's Grain Random control does next to nothing
- #1449 (Medium - fixed, not yet verified): With dense grains, notes already sounding jump in level whenever another note starts or ends
- #1450 (Low - fixed, not yet verified): With all 32 Drum Sampler Kit voices sounding, a new hit can cut off one that has only just started, while older tails ring on
- #1452 (Medium - fixed, not yet verified): Notes played while Cycle Blend's sample is still being analysed are lost, even if they are still held when it is ready

## 81. Filters, gain and tuning in devices (1 Medium)

**Shared fix:** Account for loop delay and gain.

- #1447 (Medium - fixed, not yet verified): Pitch Correct makes low voices warble at high sample rates

## 84. Selection, clipboard and paste (2 Medium, 1 Low)

**Shared fix:** Act on exactly what is picked, in the view on screen.

- #1457 (Medium - fixed, not yet verified): Paste Time puts MIDI clips on an audio track when the range was copied before the track was frozen and then flattened
- #1458 (Medium - fixed, not yet verified): Paste Time can automate the wrong return's send
- #1459 (Low - fixed, not yet verified): Paste Time makes automation lanes for devices that are no longer on the track

## 83. Song model checks and references (1 Medium, 2 Low)

**Shared fix:** Range-check what files hold; scale every beat a clip stores.

- #1460 (Low - fixed, not yet verified): A damaged Set file can hold locators, time signature changes and automation points at any finite beat
- #1461 (Low - fixed, not yet verified): Grouping tracks leaves the numbered names after it out of step, and a later insert can give two tracks the same name
- #1464 (Medium - fixed, not yet verified): A damaged Set with more than 128 pads in a drum kit can crash AbleCraft from the Chain Mixer

## 91. Recording keeps the take (2 Medium)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1466 (Medium - fixed, not yet verified): Notes recorded over a non-looping Arrangement clip past its End marker are stored but never heard
- #1470 (Medium - fixed, not yet verified): Capture MIDI spaces the notes wrongly when they were played along with a tempo lane that differs from the Set's tempo

## 69. MIDI clock, metronome and position (1 Medium)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1468 (Medium - fixed, not yet verified): With EXT sync on, a MIDI Continue starts from the insert marker instead of where playback stopped

## 100. Panels: readable, scrolling and only edits count (4 Medium, 3 Low)

**Shared fix:** Text is drawn in a colour that stands out and wraps; looking around is no edit.

- #1477 (Medium - fixed, not yet verified): Just looking around in a drum kit or rack counts as an edit: it adds undo steps, clears Redo and marks the Set as changed
- #1478 (Medium - fixed, not yet verified): Long messages in the pop-up at the bottom right can't be read to the end: the text runs out of its box and off the window
- #1479 (Medium - fixed, not yet verified): In the light themes, what a script prints is almost invisible in the Script window
- #1480 (Low - fixed, not yet verified): In the light themes, the warning that a rack's plug-in is missing can hardly be read
- #1481 (Medium - fixed, not yet verified): Moving through the browser list with the Up and Down keys loses the selected row: the list doesn't scroll along
- #1482 (Low - fixed, not yet verified): Pressing the crossfader's handle moves it towards B at once
- #1485 (Low - fixed, not yet verified): Some Drum Bus controls can't be mapped to a MIDI controller or a key: Trim, Output and Dry/Wet, the Drive Type buttons and Comp
