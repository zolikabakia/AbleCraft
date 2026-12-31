# Fix groups

The open findings of [`ISSUES(124).md`](../ISSUES(124).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-31 08:47 UTC: every finding of `ISSUES(124).md` in its group.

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

## 33. Plug-in hosting (2 Medium, 2 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #183 (Low - fixed in part): After a plug-in was loaded, a window error is lost and the exit code is 0
- #727 (Medium - fixed, not yet verified): The fix for the window going black after a plug-in editor opens or closes works only on Windows
- #788 (Medium - fixed, not yet verified): On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own (#727's fix)
- #1523 (Low - fixed, not yet verified): On a keyboard that isn't QWERTY, the computer MIDI keyboard plays other notes while a plug-in's window is in front than it does in AbleCraft's own window

## 6. Interface details (4 Low)

**Shared fix:** Small per-widget fixes.

- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #1560 (Low - fixed, not yet verified): The Auto Filter's Morph knob is dimmed and the Info View says it does nothing ("Only with the Morph filter type") while the Vowel type is on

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

## 64. Script window (1 Medium, 1 Low)

**Shared fix:** one sandboxed script engine behind both the window and the assistant's tools: one undo step, a trial run, limits

- #1045 (Low - fixed, not yet verified): a Script window where the person and the AI write and run the same scripts
- #1519 (Medium - fixed, not yet verified): An assistant's version stays beside the editor after the person opens another script, and Use It then puts it over that other script

## 70. Audio devices that go away or change (4 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged
- #1334 (Medium - fixed, not yet verified): On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's
- #1335 (Medium - fixed, not yet verified): On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format

## 76. Plug-in hosting (2 Medium)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes
- #1535 (Medium - fixed, not yet verified): Using the other format of a missing plug-in leaves the old one's automation behind in the Set

## 89. Release publishing (2 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open

## 65. Renders for freeze, bounce, export and consolidate (1 High, 2 Medium, 2 Low)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1471 (Medium - fixed, not yet verified): Changes made to a Surround Panner while its track is frozen are lost without a word at Unfreeze
- #1495 (Low - fixed, not yet verified): A Set saved with a MIDI track frozen before #1467 still has Monitor In on the frozen audio track
- #1496 (Low - fixed, not yet verified): looking_around_in_a_device_is_no_edit passes when show_in_device changes only the open Set and not the kept step, and doesn't try the mouse wheel over the pads
- #1504 (High - fixed, not yet verified): Audio clips jump or crackle when the tempo changes while they play
- #1544 (Medium - fixed, not yet verified): Unfreezing a duplicated or pasted frozen track loses its Surround Panner and the panner's automation

## 88. Checks that measure or pass on nothing (1 Low)

**Shared fix:** Tests share no program-wide state.

- #1497 (Low - fixed, not yet verified): #1484's test doesn't drag the Start flag on the note editor's ruler (src/detail.rs:2086), which has its own limit

## 72. Scripts: limits and isolation (1 Medium)

**Shared fix:** Count all of a run's time; versions can't be from another run.

- #1493 (Medium - fixed, not yet verified): A script's app.reset_device compares the saved default with the plug-in patch the Set last knew, not the one running (the gap left by #1419: the menu, the title bar and the assistants' tool take the running patch first)

## 79. Files keep everything and say what is missing (2 High)

**Shared fix:** Keep the path of what is missing and name what is left out.

- #1500 (High - fixed, not yet verified): The Feature Showcase demo's drum kit points at samples in the author's own user folder, so on every other computer its drums are missing
- #1554 (High - fixed, not yet verified): On exit AbleCraft can delete Freeze and Bounce files that a saved Set still uses

## 98. Musical time in devices and the window kept free (2 Low)

**Shared fix:** Synced devices take the bar from the transport; long work runs on its own thread.

- #1498 (Low - fixed, not yet verified): Stems are thrown away when Collect All and Save is used while they are being separated: the clip is matched by its sample's path too, which Collect All changes
- #1499 (Low - fixed, not yet verified): When the track was frozen while its stems were separated, the message says the clip is no longer there instead of that the track was frozen: a frozen track holds its render, so the clip isn't found first

## 100. Panels: readable, scrolling and only edits count (1 Medium, 2 Low)

**Shared fix:** Text is drawn in a colour that stands out and wraps; looking around is no edit.

- #1494 (Low - fixed, not yet verified): Other warnings still use fixed colours in the light themes: 'Missing: file' on a clip (missing.rs:113, contrast 1.0 to 1.3 on a clip's body), the missing devices in a frozen track's list (missing.rs:506), and the red line number of a script's error (scripteditor.rs:423, 1.6 to 2.9)
- #1525 (Low - fixed, not yet verified): A missing plug-in's placeholder cuts off the start of the plug-in's name
- #1562 (Medium - fixed, not yet verified): In the light themes, what is typed into a control bar number (tempo, position and so on) can hardly be read

## 68. Notes and controllers in the engine (1 High, 3 Medium)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1501 (High - fixed, not yet verified): Deleting (or moving to another track or rack) a MIDI effect while it holds notes leaves those notes sounding until Stop
- #1502 (Medium - fixed, not yet verified): Adding or switching on a timed MIDI effect while a key or clip note is down makes that note hang
- #1510 (Medium - fixed, not yet verified): A note-off for a note the instrument never received can cut another held note of the same pitch
- #1526 (Medium - fixed, not yet verified): Notes on a Multi Sampler can hang after the device or its track stops running while the sustain pedal is down

## 71. Per-block work and modulation (2 Medium, 1 Low)

**Shared fix:** No allocation per block.

- #1503 (Medium - fixed, not yet verified): Deleting a track that keys a sidechain leaves the listening device keyed for good by the deleted track's last 64 samples
- #1508 (Medium - fixed, not yet verified): A deactivated clip still moves the track's controls and bends its notes
- #1513 (Low - fixed, not yet verified): After Reset to Defaults (or its Undo) on a hosted plug-in, a control under automation can go back to the old patch's value

## 101. Track Delay (1 High, 2 Medium)

**Shared fix:** The wait for a track that plays early is counted once on every path, and in the click and the export.

- #1505 (High - fixed, not yet verified): One track with a negative Track Delay puts every return and every grouped track out of time with the rest
- #1506 (Medium - fixed, not yet verified): With a negative Track Delay in the Set, the metronome runs ahead of the music
- #1507 (Medium - fixed, not yet verified): An export or stem of a Set with a negative Track Delay starts with silence and loses the same length at its end

## 97. Effects: held sound, tails and stereo (1 High, 3 Medium, 1 Low)

**Shared fix:** What is held or still ringing is neither changed nor cut short, and both sides are treated alike.

- #1509 (Low - fixed, not yet verified): Switching Hi-Quality off cuts the ringing of an effect that doesn't report a tail
- #1538 (Medium - fixed, not yet verified): Dense grain textures pulse in level instead of sounding steady once a voice wants more grains than its share of the pool
- #1539 (High - fixed, not yet verified): With Lookahead on (the default), the Saturating Limiter clicks 3 ms before a loud hit
- #1541 (Medium - fixed, not yet verified): Turning or automating Delay on the Stereo Widener crackles while sound plays
- #1542 (Medium - fixed, not yet verified): Stutter Repeat never repeats anything when Interval is no longer than Grid

## 66. Session launch, stop and recording state (2 Medium, 1 Low)

**Shared fix:** Launches, stops and Set changes finish what is running first.

- #1511 (Medium - fixed, not yet verified): A clip or scene waiting to launch starts off the bar when the playhead is moved before it starts
- #1555 (Low - fixed, not yet verified): A duplicated scene stops tracks that the original scene leaves playing
- #1557 (Medium - fixed, not yet verified): Pasting a clip in the Arrangement while the song plays makes playback jump

## 69. MIDI clock, metronome and position (1 Medium)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1512 (Medium - fixed, not yet verified): With the metronome off, a count-in clicks once too often, on the first beat of the recording

## 102. MIDI ports on Linux (2 Medium)

**Shared fix:** Own ports are left out and a port is known by its name, not its number.

- #1514 (Medium - fixed, not yet verified): On Linux, Rescan MIDI Inputs makes AbleCraft hear its own MIDI output, so notes sent to a synth come back in and play again
- #1522 (Medium - fixed, not yet verified): On Linux, MIDI port settings can be forgotten when a device is plugged in again

## 74. Network Sync and assistant connection (1 Medium)

**Shared fix:** Compare positions in a unit both sides share.

- #1515 (Medium - fixed, not yet verified): A copy that joins Network Sync can still switch a running session to its own tempo when the session's copies started at about the same time (#601 again)

## 103. Assistant and script requests (3 Medium, 3 Low)

**Shared fix:** What is asked is what happens: nothing given is ignored or taken for something else.

- #1516 (Medium - fixed, not yet verified): A click meant for one assistant request can allow the next one, which the person never read
- #1517 (Medium - fixed, not yet verified): A negative number from an assistant or script is taken as "not given", so the wrong thing is changed without an error
- #1518 (Medium - fixed, not yet verified): When an assistant gives both a scene and an Arrangement clip number, the Session clip is changed and the clip number is ignored without a word
- #1520 (Low - fixed, not yet verified): Misspelt or wrongly typed settings are still ignored for two tools, so #1076's fix is incomplete
- #1521 (Low - fixed, not yet verified): Launching a deactivated clip tells the assistant to do something it can't
- #1524 (Low - fixed, not yet verified): The control server's access token is written to the log

## 96. Live Sets, racks and presets come in whole (3 Medium, 3 Low)

**Shared fix:** Read what the file holds in every layout it uses, and name in the notes what is left out.

- #1527 (Low - fixed, not yet verified): A warped Live clip whose steady tempo is outside 20 to 999 BPM plays at the wrong speed
- #1528 (Medium - fixed, not yet verified): A Live Delay with one side synced and the other in milliseconds imports with both sides in one mode, and nothing is said
- #1529 (Low - fixed, not yet verified): Macros 9 to 16 of a Live 11 or 12 rack are dropped without a word
- #1530 (Medium): The clip envelopes of an unwarped audio clip may run at the wrong speed
- #1531 (Low): Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows
- #1534 (Medium - fixed, not yet verified): A looped Live Sampler with several samples loops one frame short, so short loops play sharp

## 78. SFZ and SoundFont playback rules (2 Medium)

**Shared fix:** Read the opcodes as the format says.

- #1532 (Medium - fixed, not yet verified): An SFZ region tuned by more than a semitone plays out of tune
- #1533 (Medium - fixed, not yet verified): A SoundFont with more than 512 MB of samples loses zones without a word

## 80. Audio to notes, grooves and tempo lanes (2 Medium)

**Shared fix:** Use the clip as it is heard.

- #1536 (Medium - fixed, not yet verified): Converting a warped audio clip that has a Groove Pool groove gives MIDI without the feel that is heard
- #1548 (Medium - fixed, not yet verified): Slicing a long looping clip can still leave the start of every loop pass silent (#1456 again, for clips with more slices than pads)

## 81. Filters, gain and tuning in devices (1 High)

**Shared fix:** Account for loop delay and gain.

- #1537 (High - fixed, not yet verified): The Auto Filter can put out an enormous burst (thousands to trillions of times full scale) when its cutoff jumps many octaves at once

## 85. Note, envelope and marker editing (3 Medium, 1 Low)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1540 (Medium - fixed, not yet verified): Span's Legato squashes notes to almost nothing in a clip that doesn't loop and whose End marker lies past the loop's end
- #1552 (Medium - fixed, not yet verified): Just pressing a clip's right edge in the Arrangement can change its length, without any movement
- #1558 (Low - fixed, not yet verified): A quick drag on a clip envelope point can add a new point instead of moving the one grabbed
- #1559 (Medium - fixed, not yet verified): The clip panel's Legato button squashes notes to almost nothing in a clip with Loop off whose End marker lies past the loop's length

## 91. Recording keeps the take (2 High, 1 Medium)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1543 (High - fixed, not yet verified): A recording is thrown away when its track has a very long name
- #1553 (High - fixed, not yet verified): An audio recording is lost for good when its file can't be written
- #1556 (Medium - fixed, not yet verified): Capture MIDI can throw away a long held note and everything before it, although the playing never paused

## 84. Selection, clipboard and paste (3 Medium)

**Shared fix:** Act on exactly what is picked, in the view on screen.

- #1545 (Medium - fixed, not yet verified): Paste Time can put a frozen track's rendered audio onto the unfrozen MIDI track, where it is silent
- #1547 (Medium - fixed, not yet verified): Paste Time loses a Surround Panner's automation when the track was frozen or unfrozen between the copy and the paste
- #1549 (Medium - fixed, not yet verified): A Shift block of Session slots covers other slots after a scene is put in or taken out inside it

## 94. The time ruler and its tests (3 Medium)

**Shared fix:** Bar lines and bar numbers come from the ruler; each rule has a test that fails without it.

- #1546 (Medium - fixed, not yet verified): Two bars in a row get the same number when a time signature change comes less than half a bar after a bar line
- #1550 (Medium - fixed, not yet verified): In a Set that begins with a short time signature, a beat-sized grid snaps only to whole bars after a change to a longer one
- #1563 (Medium - fixed, not yet verified): For an Arrangement clip after a time signature change, the clip panel counts Start, End, Position and Length in bars of the Set's first signature, and shows that signature under Signature (line 534)

## 99. Commands act on what is shown and picked (2 Medium)

**Shared fix:** One check for what a command works on; no Undo step when nothing changes.

- #1551 (Medium - fixed, not yet verified): A clip dragged sideways and then onto another track leaves the first track's automation shifted for good
- #1561 (Medium - fixed, not yet verified): Letting go of a browser drag over the browser, the Info View or the History panel can still replace a Drum Kit pad that is scrolled out of sight beneath it

## 104. Export from the command line (4 Medium)

**Shared fix:** The export takes what the window opens, waits for what it needs and fails on what the file would lack.

- #1564 (Medium - fixed, not yet verified): `--export` can still write a file with a plug-in's part missing, say "exported ..." and end with code 0
- #1565 (Medium - fixed, not yet verified): On a computer where no plug-in scan has been saved yet, `--export` refuses a Set and says its plug-ins are not installed although they are
- #1566 (Medium - fixed, not yet verified): `--export` can't export a Live Set, although the command line accepts one and the manual's table says an .als opens too
- #1567 (Medium - fixed, not yet verified): `--export` refuses a Set for samples the export would never play

## 90. Copies and stranded comments (4 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1568 (Low - fixed, not yet verified): The theme tests' turn-taking lock is left over: since #1479 `in_use` (theme.rs:283-290) keeps the theme, brightness and saturation in a thread_local in tests, so no test can switch another's theme
- #1569 (Low - fixed, not yet verified): quick_hits_dont_run_into_each_other (461-465 and 477-484) repeats the set-up of a_drum_loops_quiet_start_is_no_hit (435-448): an empty Set at a tempo, one audio track, a clip playing the samples x in slot 0, track and clip picked, convert_to_midi("drums"), then the same long search for the new MIDI track's clip
- #1570 (Low - fixed, not yet verified): a_waveform_is_drawn_as_it_plays (373-395) repeats the set-up of an_arrangement_clip_is_drawn_as_it_plays (260-281): new_app in the Arrangement, the loop/start/end/looping values put on the clip, the clip placed with its offset in the lane or in a new take lane, finish_edit, zoom 40 and scroll 0, a 1400x700 Harness drawn twice, and the ruler's left edge
- #1571 (Low - fixed, not yet verified): The two new test modules start_marker_tests and edge_tests each have their own `with` (1569-1578 and 1864-1875): the same empty Set, MIDI track, clip "c" with looping set, one ArrClip at 0 and song.fix()
