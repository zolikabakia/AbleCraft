# Fix groups

The open findings of [`ISSUES(89).md`](../ISSUES(89).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-31 20:49 UTC: every finding of `ISSUES(89).md` in its group.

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

## 70. Audio devices that go away or change (4 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged
- #1334 (Medium - fixed, not yet verified): On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's
- #1335 (Medium - fixed, not yet verified): On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format

## 76. Plug-in hosting (2 Medium)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes
- #1587 (Medium): The first CLAP or VST3 plug-in used in each run freezes the window while every installed plug-in of that format is loaded, not just the one needed

## 89. Release publishing (2 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open

## 88. Checks that measure or pass on nothing (1 Low)

**Shared fix:** Tests share no program-wide state.

- #1579 (Low): No test covers Capture MIDI and the keys still held at Stop going by the place that is heard (src/app.rs:2687, 4676): with either put back to the transport's own place all recording and capture tests pass

## 101. Track Delay (1 Medium)

**Shared fix:** The wait for a track that plays early is counted once on every path, and in the click and the export.

- #1506 (Medium - fixed in part): With a negative Track Delay in the Set, the metronome runs ahead of the music

## 96. Live Sets, racks and presets come in whole (5 Medium, 1 Low)

**Shared fix:** Read what the file holds in every layout it uses, and name in the notes what is left out.

- #1530 (Medium): The clip envelopes of an unwarped audio clip may run at the wrong speed
- #1531 (Low): Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows
- #1590 (Medium): A Live Sampler whose zones are split by its sample selector plays every one of those layers at once on each note
- #1594 (Medium): A Live Simpler in Slice mode comes in as a plain Sampler that plays the whole sample from every key, with nothing said about it
- #1595 (Medium): A back-and-forth sustain loop in a Live Sampler with several samples turns into a plain forward loop without a word
- #1596 (Medium): A Live Drum Rack's macros are lost without being named, along with their mappings and automation

## 91. Recording keeps the take (2 Medium, 1 Low)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1578 (Low): Automation recorded by moving a control while the song plays is written at the transport's place, not where it is heard: with Delay Compensation's wait it lies that much late, as takes did before #1506/#1572 (older than this cycle; seen by reading only)
- #1613 (Medium): Recordings that could not be written to disk in one Set stay pending after another Set is opened
- #1618 (Medium): Recording audio into a Session slot from a stopped transport can be cancelled at once, while the status says "Recording into the slot"

## 68. Notes and controllers in the engine (1 High, 2 Medium)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1580 (Medium): A note can hang until Stop when two notes of the same pitch in a clip begin on the same frame
- #1582 (Medium): MIDI Humanize can silence a looping sustained note shortly after it restarts
- #1607 (High): Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did'

## 71. Per-block work and modulation (1 Medium)

**Shared fix:** No allocation per block.

- #1581 (Medium): Drawing a Transposition envelope on an unwarped audio clip makes the audio race, run backwards or jump instead of gliding in pitch

## 67. Delay Compensation for keys and cue (1 Medium)

**Shared fix:** Work the lags out for every path, kit returns too.

- #1583 (Medium): Volume, pan and send automation is heard early whenever Delay Compensation makes the tracks wait

## 69. MIDI clock, metronome and position (2 Medium)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1584 (Medium): Hardware following MIDI clock, and synths played through MIDI To, run ahead of the music by Delay Compensation's whole wait
- #1589 (Medium): AbleCraft may never follow the tempo of MIDI clock that arrives in bunches, as it can from another program over a virtual MIDI port

## 66. Session launch, stop and recording state (1 Medium)

**Shared fix:** Launches, stops and Set changes finish what is running first.

- #1585 (Medium): Clicking the launch button of a deactivated Gate or Repeat clip stops the clip that is playing on that track

## 65. Renders for freeze, bounce, export and consolidate (2 High, 1 Medium)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1586 (High): "Main mix and each track" writes a silent file, with no warning, for a track set to Ext
- #1606 (High): Consolidating a time range that begins in the middle of a held MIDI note silences the rest of that note
- #1608 (Medium): Consolidating audio clips that have a Pan clip envelope pans the result twice when the track isn't centred

## 74. Network Sync and assistant connection (1 Medium)

**Shared fix:** Compare positions in a unit both sides share.

- #1588 (Medium): With Start/Stop Sync on, a copy that is only joining a Network Sync session can start playing by itself

## 104. Export from the command line (1 Medium)

**Shared fix:** The export takes what the window opens, waits for what it needs and fails on what the file would lack.

- #1591 (Medium): `--export` still refuses a Set because of samples or plug-ins on a muted track, or on a muted rack chain, that the file would never contain

## 79. Files keep everything and say what is missing (3 Medium)

**Shared fix:** Keep the path of what is missing and name what is left out.

- #1592 (Medium): Save Kit loses each pad's level, pan, mute, solo, tuning and choke group, and the pads' own effects, without saying so
- #1593 (Medium): Loading a kit into a Drum Kit plays the new samples with the old kit's pad settings
- #1600 (Medium): Saving a device preset or an extracted groove fails when the device or clip has a very long name

## 78. SFZ and SoundFont playback rules (1 Medium)

**Shared fix:** Read the opcodes as the format says.

- #1597 (Medium): SFZ regions with a `volume` above 6 dB play too quietly

## 102. MIDI ports on Linux (1 Medium)

**Shared fix:** Own ports are left out and a port is known by its name, not its number.

- #1598 (Medium): On Linux, new MIDI tracks made from a saved default track can stay silent on the external synth they are routed to

## 80. Audio to notes, grooves and tempo lanes (3 Medium)

**Shared fix:** Use the clip as it is heard.

- #1599 (Medium): Convert Melody or Harmony can write wrong pitches for a Repitch clip when the song's tempo changes along the Arrangement
- #1609 (Medium): Slice to New MIDI Track gives slices of a Repitch-warped clip the wrong pitch
- #1610 (Medium): Convert to MIDI and Slice to New MIDI Track make a clip with the wrong loop length when the source loop is shorter than a sixteenth note

## 82. Voices, tails and state in devices (1 Medium)

**Shared fix:** Release and level followers behave as their settings say.

- #1601 (Medium): A ringing drum hit is cut dead with a click when Decay is turned or automated down

## 81. Filters, gain and tuning in devices (1 Medium)

**Shared fix:** Account for loop delay and gain.

- #1602 (Medium): The Auto Filter's Comb type can crackle or sound gritty while its frequency moves

## 85. Note, envelope and marker editing (2 Medium)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1603 (Medium): Span's Legato cuts a sounding note short at a switched-off note
- #1617 (Medium): Clicking a key beside the note editor does not select the notes of that pitch; only a drag or a long press does

## 97. Effects: held sound, tails and stereo (2 Medium)

**Shared fix:** What is held or still ringing is neither changed nor cut short, and both sides are treated alike.

- #1604 (Medium): The Bus Compressor holds the sound down after a pause, however long the pause was
- #1605 (Medium): Tempo Echo's Repitch glide never reaches a long delay time, and Freeze then dulls the sound

## 99. Commands act on what is shown and picked (4 Medium)

**Shared fix:** One check for what a command works on; no Undo step when nothing changes.

- #1611 (Medium): Ctrl+L in the Session View can switch on and move the Arrangement loop to a time selection that isn't on screen
- #1612 (Medium): Pressing Undo on a control surface while the song plays with Automation Arm on writes the undone volume or pan move into the track's automation
- #1614 (Medium): Dragging a time selection in the Arrangement while the song plays makes playback jump to the start of the selection
- #1619 (Medium): After picking a device with Left or Right in the Device View, Delete, Copy, Cut and Duplicate can act on the selected clip and not on the highlighted device

## 83. Song model checks and references (1 Medium)

**Shared fix:** Range-check what files hold; scale every beat a clip stores.

- #1615 (Medium): Group on a device silently stops the modulation on it

## 92. Clips and views drawn (1 Medium)

**Shared fix:** Draw and scroll only what is on screen, on the same grid as the bars.

- #1616 (Medium): A clip dragged over a neighbouring track and back to its own leaves its automation behind, although Lock Envelopes is off
