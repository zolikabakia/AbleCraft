# Fix groups

The open findings of [`ISSUES(206).md`](../ISSUES(206).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2027-01-01 02:21 UTC: every finding of `ISSUES(206).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (5 High, 9 Medium, 9 Low)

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
- #1657 (Low - fixed, not yet verified): An incremental build can ship outdated licence texts in `--licences` and the About window
- #1664 (Medium - fixed, not yet verified): `sh install.sh --dir Apps` can install into the wrong place when the person's shell exports CDPATH. `cd "$2" && pwd` then searches CDPATH first and also prints the folder it found, so `bin_dir` holds two lines and may name another folder than the one `mkdir -p` just made
- #1671 (Low - fixed, not yet verified): Saying No to the installer can still leave a new empty folder behind
- #1672 (Low - fixed, not yet verified): `sh install.sh --dir FOLDER --remove` installs AbleCraft instead of removing it
- #1673 (Low - fixed, not yet verified): With an XDG folder variable that isn't a whole path, the installer writes into the folder it was started from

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

## 76. Plug-in hosting (3 Medium, 2 Low)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes
- #1587 (Medium - fixed, not yet verified): The first CLAP or VST3 plug-in used in each run freezes the window while every installed plug-in of that format is loaded, not just the one needed
- #1685 (Low - fixed, not yet verified): Each run that scans plug-ins leaves an empty `plugin-scan-<process id>.lock` file in AbleCraft's folder for good
- #1714 (Low - fixed, not yet verified): A plug-in added inside a rack chain or a kit doesn't open its own window, though one added on the track does
- #1736 (Medium): A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened

## 89. Release publishing (4 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open
- #1675 (Low - fixed, not yet verified): A test or build that hangs in the Build workflow holds its runner for GitHub's default of 6 hours
- #1676 (Low - fixed, not yet verified): The fix list's links to ISSUES and FIXED.md are broken for branches with special characters in their name

## 88. Checks that measure or pass on nothing (2 Medium, 14 Low)

**Shared fix:** Tests share no program-wide state.

- #1579 (Low - fixed, not yet verified): No test covers Capture MIDI and the keys still held at Stop going by the place that is heard (src/app.rs:2687, 4676): with either put back to the transport's own place all recording and capture tests pass
- #1652 (Low - fixed, not yet verified): Several sound tests pass when a device puts out NaN, because `f32::max` drops NaN and the largest value or difference stays 0
- #1653 (Low - fixed, not yet verified): A `--stress`, `--profile` or `--bench` run can lose its whole report after many minutes of measuring
- #1655 (Low - fixed, not yet verified): Every run of the test suite leaves three Freeze recordings of about 2 MB each on the disk for good
- #1656 (Low - fixed, not yet verified): The random-edit fuzz tests a track deletion that the app never makes
- #1658 (Low - fixed, not yet verified): Setting both golden variables records every device again, not only the ones named
- #1660 (Low - fixed, not yet verified): The fuzz's `check` accepts a Set in which a track has the same id as Main
- #1661 (Low - fixed, not yet verified): The stress report's table of edits counts edits that did nothing
- #1665 (Medium - fixed, not yet verified): The Linux feature check can say "all checks passed" although an MCP call was refused
- #1666 (Medium - fixed, not yet verified): The check's own `[level 0-3] [confirm 0/1]` arguments give a false FAIL for anything but level 3 with confirm 0
- #1667 (Low - fixed, not yet verified): The MCP check can end in a Python traceback instead of its verdict, losing the failures it already collected
- #1668 (Low - fixed, not yet verified): A failed `initialize` is not counted as a failure
- #1669 (Low - fixed, not yet verified): The script says it checks that the undo's answer is "Undone.", but it never does
- #1670 (Low - fixed, not yet verified): A mistyped or failed step doesn't stop the run, although the header says "A step it doesn't know stops the run"
- #1674 (Low - fixed, not yet verified): The Windows program check fails a good build when its folder's path has an apostrophe
- #1709 (Low - fixed, not yet verified): The filter-burst test passes a filter that gives infinity or NaN even at rest

## 101. Track Delay (1 Medium)

**Shared fix:** The wait for a track that plays early is counted once on every path, and in the click and the export.

- #1506 (Medium - fixed, not yet verified): With a negative Track Delay in the Set, the metronome runs ahead of the music

## 96. Live Sets, racks and presets come in whole (5 Medium, 1 Low)

**Shared fix:** Read what the file holds in every layout it uses, and name in the notes what is left out.

- #1530 (Medium): The clip envelopes of an unwarped audio clip may run at the wrong speed
- #1531 (Low): Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows
- #1590 (Medium - fixed, not yet verified): A Live Sampler whose zones are split by its sample selector plays every one of those layers at once on each note
- #1594 (Medium - fixed, not yet verified): A Live Simpler in Slice mode comes in as a plain Sampler that plays the whole sample from every key, with nothing said about it
- #1595 (Medium - fixed, not yet verified): A back-and-forth sustain loop in a Live Sampler with several samples turns into a plain forward loop without a word
- #1596 (Medium - fixed, not yet verified): A Live Drum Rack's macros are lost without being named, along with their mappings and automation

## 91. Recording keeps the take (2 Medium, 2 Low)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1578 (Low - fixed, not yet verified): Automation recorded by moving a control while the song plays is written at the transport's place, not where it is heard: with Delay Compensation's wait it lies that much late, as takes did before #1506/#1572 (older than this cycle; seen by reading only)
- #1613 (Medium - fixed, not yet verified): Recordings that could not be written to disk in one Set stay pending after another Set is opened
- #1618 (Medium - fixed, not yet verified): Recording audio into a Session slot from a stopped transport can be cancelled at once, while the status says "Recording into the slot"
- #1713 (Low - fixed, not yet verified): Capture MIDI loses a note when the same pitch is held on two channels or two keyboards

## 68. Notes and controllers in the engine (1 High, 2 Medium, 1 Low)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1580 (Medium - fixed, not yet verified): A note can hang until Stop when two notes of the same pitch in a clip begin on the same frame
- #1582 (Medium - fixed, not yet verified): MIDI Humanize can silence a looping sustained note shortly after it restarts
- #1607 (High - fixed, not yet verified): Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did'
- #1680 (Low - fixed, not yet verified): CC Control inside an instrument rack's chain sends its messages in the reverse order from one on the track

## 71. Per-block work and modulation (1 Medium, 1 Low)

**Shared fix:** No allocation per block.

- #1581 (Medium - fixed, not yet verified): Drawing a Transposition envelope on an unwarped audio clip makes the audio race, run backwards or jump instead of gliding in pitch
- #1681 (Low - fixed, not yet verified): A burst of controller messages can make the audio thread ask the system for memory, which can cause a dropout

## 67. Delay Compensation for keys and cue (1 Medium)

**Shared fix:** Work the lags out for every path, kit returns too.

- #1583 (Medium - fixed, not yet verified): Volume, pan and send automation is heard early whenever Delay Compensation makes the tracks wait

## 69. MIDI clock, metronome and position (2 Medium, 1 Low)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1584 (Medium - fixed, not yet verified): Hardware following MIDI clock, and synths played through MIDI To, run ahead of the music by Delay Compensation's whole wait
- #1589 (Medium - fixed, not yet verified): AbleCraft may never follow the tempo of MIDI clock that arrives in bunches, as it can from another program over a virtual MIDI port
- #1679 (Low - fixed, not yet verified): The Tempo Follower hears a damaged input when the sound card's buffer isn't a multiple of 64 frames

## 66. Session launch, stop and recording state (1 Medium)

**Shared fix:** Launches, stops and Set changes finish what is running first.

- #1585 (Medium - fixed, not yet verified): Clicking the launch button of a deactivated Gate or Repeat clip stops the clip that is playing on that track

## 65. Renders for freeze, bounce, export and consolidate (2 High, 1 Medium, 1 Low)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1586 (High - fixed, not yet verified): "Main mix and each track" writes a silent file, with no warning, for a track set to Ext
- #1606 (High - fixed, not yet verified): Consolidating a time range that begins in the middle of a held MIDI note silences the rest of that note
- #1608 (Medium - fixed, not yet verified): Consolidating audio clips that have a Pan clip envelope pans the result twice when the track isn't centred
- #1716 (Low - fixed, not yet verified): Export settings chosen for a stems export can be forgotten at the next start

## 74. Network Sync and assistant connection (1 Medium, 3 Low)

**Shared fix:** Compare positions in a unit both sides share.

- #1588 (Medium - fixed, not yet verified): With Start/Stop Sync on, a copy that is only joining a Network Sync session can start playing by itself
- #1684 (Low - fixed, not yet verified): An assistant connected through `--mcp-stdio` gets no answer to anything else while one call is waiting
- #1691 (Low - fixed, not yet verified): A request over 1 MiB is turned down with an empty 413 answer, so through the bridge the assistant reads only "AbleCraft answered 413: "
- #1732 (Low): The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested

## 104. Export from the command line (1 Medium, 2 Low)

**Shared fix:** The export takes what the window opens, waits for what it needs and fails on what the file would lack.

- #1591 (Medium - fixed, not yet verified): `--export` still refuses a Set because of samples or plug-ins on a muted track, or on a muted rack chain, that the file would never contain
- #1654 (Low - fixed, not yet verified): `ablecraft --screenshot` ends with exit code 0 when no picture was written
- #1662 (Low - fixed, not yet verified): On Windows, error messages from `ablecraft.exe` may vanish when only standard output is redirected

## 79. Files keep everything and say what is missing (3 Medium, 9 Low)

**Shared fix:** Keep the path of what is missing and name what is left out.

- #1592 (Medium - fixed, not yet verified): Save Kit loses each pad's level, pan, mute, solo, tuning and choke group, and the pads' own effects, without saying so
- #1593 (Medium - fixed, not yet verified): Loading a kit into a Drum Kit plays the new samples with the old kit's pad settings
- #1600 (Medium - fixed, not yet verified): Saving a device preset or an extracted groove fails when the device or clip has a very long name
- #1632 (Low - fixed, not yet verified): Cycle Blend doesn't say when a source's sample file is missing
- #1639 (Low - fixed, not yet verified): Changing the Autosaves folder in Settings doesn't move this run's autosaves, and nothing says so
- #1641 (Low - fixed, not yet verified): Locate Missing Samples reports success when nothing was missing
- #1642 (Low - fixed, not yet verified): Every audio file under Current Project is tagged as WAV. The rows get a fixed Format tag "WAV"; check whether `wav_files_cached` also returns the other audio types AbleCraft reads (`is_audio_ext`)
- #1682 (Low - fixed, not yet verified): Importing a damaged or cut-off MIDI file, or one past the reader's event limit, says it was imported and doesn't mention that part of it is missing
- #1683 (Low - fixed, not yet verified): Import MIDI File never mentions a file's time signature when it differs from the Set's, although it does mention a different tempo
- #1692 (Low - fixed, not yet verified): A clip exported with Export MIDI Clip carries no time signature, so other programs open a 3/4 or 7/8 clip as 4/4
- #1694 (Low - fixed, not yet verified): On Linux, a relative `XDG_DATA_HOME` or an empty `HOME` makes AbleCraft write its file-type files into whatever folder it was started from
- #1715 (Low - fixed, not yet verified): Save a Copy says it worked although the copy names recordings that have no file

## 78. SFZ and SoundFont playback rules (1 Medium)

**Shared fix:** Read the opcodes as the format says.

- #1597 (Medium - fixed, not yet verified): SFZ regions with a `volume` above 6 dB play too quietly

## 102. MIDI ports on Linux (1 Medium)

**Shared fix:** Own ports are left out and a port is known by its name, not its number.

- #1598 (Medium - fixed, not yet verified): On Linux, new MIDI tracks made from a saved default track can stay silent on the external synth they are routed to

## 80. Audio to notes, grooves and tempo lanes (3 Medium, 2 Low)

**Shared fix:** Use the clip as it is heard.

- #1599 (Medium - fixed, not yet verified): Convert Melody or Harmony can write wrong pitches for a Repitch clip when the song's tempo changes along the Arrangement
- #1609 (Medium - fixed, not yet verified): Slice to New MIDI Track gives slices of a Repitch-warped clip the wrong pitch
- #1610 (Medium - fixed, not yet verified): Convert to MIDI and Slice to New MIDI Track make a clip with the wrong loop length when the source loop is shorter than a sixteenth note
- #1630 (Low - fixed, not yet verified): Slicing a long sample merges everything after the 92nd slice into one, without saying so
- #1710 (Low - fixed, not yet verified): Consolidating audio drops the clip's own time signature, while consolidating MIDI keeps it

## 82. Voices, tails and state in devices (1 Medium, 4 Low)

**Shared fix:** Release and level followers behave as their settings say.

- #1601 (Medium - fixed, not yet verified): A ringing drum hit is cut dead with a click when Decay is turned or automated down
- #1701 (Low - fixed, not yet verified): High notes on Mallet Physics can tick as their pitch bends
- #1704 (Low - fixed, not yet verified): The Duo Synth's `reset` leaves the sustain pedal, the notes it holds and the queued notes as they were, while the instruments in src/inst.rs call `ev.let_go()` there (#1526)
- #1705 (Low - fixed, not yet verified): Turning the grain Position to 100 % plays the start of the sample instead of its end
- #1707 (Low - fixed, not yet verified): High notes on the Duo Synth's Harmonic engine can tick as their pitch bends

## 81. Filters, gain and tuning in devices (1 Medium, 3 Low)

**Shared fix:** Account for loop delay and gain.

- #1602 (Medium - fixed, not yet verified): The Auto Filter's Comb type can crackle or sound gritty while its frequency moves
- #1700 (Low - fixed, not yet verified): A fast sweep of the Auto Filter's Morph type can sound stepped
- #1703 (Low - fixed, not yet verified): The later part of a long impulse response is resampled roughly
- #1706 (Low - fixed, not yet verified): Some effects move at a different speed at another sample rate

## 85. Note, envelope and marker editing (2 Medium, 7 Low)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1603 (Medium - fixed, not yet verified): Span's Legato cuts a sounding note short at a switched-off note
- #1617 (Medium - fixed, not yet verified): Clicking a key beside the note editor does not select the notes of that pitch; only a drag or a long press does
- #1634 (Low - fixed, not yet verified): Fit to Scale can leave two identical notes on top of each other
- #1638 (Low - fixed, not yet verified): Dragging a short looped clip's End down can make it longer
- #1695 (Low - fixed, not yet verified): Legato on part of a melody runs the last selected note over the notes after it
- #1699 (Low - fixed, not yet verified): Strum leaves a hole where a chord has a switched-off note
- #1708 (Low - fixed, not yet verified): Glue throws away the expression of the notes it joins on
- #1718 (Low - fixed, not yet verified): A right-click in the velocity or chance lane changes the notes under it
- #1719 (Low - fixed, not yet verified): Painting across an existing note in Draw Mode puts a second note of the same pitch on top of it

## 97. Effects: held sound, tails and stereo (2 Medium, 3 Low)

**Shared fix:** What is held or still ringing is neither changed nor cut short, and both sides are treated alike.

- #1604 (Medium - fixed, not yet verified): The Bus Compressor holds the sound down after a pause, however long the pause was
- #1605 (Medium - fixed, not yet verified): Tempo Echo's Repitch glide never reaches a long delay time, and Freeze then dulls the sound
- #1696 (Low - fixed, not yet verified): Spectral Blur can play old sound when its Low Freq or High Freq is opened up again
- #1697 (Low - fixed, not yet verified): Pump clicks at the start of each step on a held sound
- #1698 (Low - fixed, not yet verified): Stutter Repeat sounds gritty when Pitch is turned down

## 99. Commands act on what is shown and picked (5 Medium, 6 Low)

**Shared fix:** One check for what a command works on; no Undo step when nothing changes.

- #1611 (Medium - fixed, not yet verified): Ctrl+L in the Session View can switch on and move the Arrangement loop to a time selection that isn't on screen
- #1612 (Medium - fixed, not yet verified): Pressing Undo on a control surface while the song plays with Automation Arm on writes the undone volume or pan move into the track's automation
- #1614 (Medium - fixed, not yet verified): Dragging a time selection in the Arrangement while the song plays makes playback jump to the start of the selection
- #1619 (Medium - fixed, not yet verified): After picking a device with Left or Right in the Device View, Delete, Copy, Cut and Duplicate can act on the selected clip and not on the highlighted device
- #1622 (Medium - fixed, not yet verified): Edit > Duplicate is greyed out for things the command can duplicate
- #1644 (Low - fixed, not yet verified): On macOS the system menu bar never greys or ticks anything
- #1650 (Low - fixed, not yet verified): The shortcuts shown for the three clip editors don't do what their menu entries do
- #1717 (Low - fixed, not yet verified): Hot-Swap stops working when tracks are moved, added or deleted while it is on, and the next device goes to the wrong place
- #1720 (Low - fixed, not yet verified): Insert Scene from the keyboard or the Create menu puts the new scene at the end although a scene is picked
- #1725 (Low - fixed, not yet verified): After dragging a clip's edge, Paste can go to a different track from the clip just worked on
- #1731 (Low): Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise)

## 83. Song model checks and references (2 Medium, 2 Low)

**Shared fix:** Range-check what files hold; scale every beat a clip stores.

- #1615 (Medium - fixed, not yet verified): Group on a device silently stops the modulation on it
- #1621 (Medium - fixed, not yet verified): Extract Chain silently loses the automation and macro control of the chain's devices
- #1711 (Low - fixed, not yet verified): After a take lane is deleted, the next one can get a name that another lane on the track already has
- #1721 (Low - fixed, not yet verified): A MIDI effect that was grouped into a rack can't be moved left past another MIDI effect any more

## 92. Clips and views drawn (3 Medium, 6 Low)

**Shared fix:** Draw and scroll only what is on screen, on the same grid as the bars.

- #1616 (Medium - fixed, not yet verified): A clip dragged over a neighbouring track and back to its own leaves its automation behind, although Lock Envelopes is off
- #1626 (Medium - fixed, not yet verified): The status bar's Clip Overview shows the wrong part of the sound for an audio clip that uses only part of its file
- #1627 (Medium - fixed, not yet verified): The Auto Pan's display draws the wrong wave for five of its seven Waveform choices
- #1628 (Low - fixed, not yet verified): The Clip Overview cuts off a clip that plays past its loop length
- #1631 (Low - fixed, not yet verified): Dragging the S or E flag makes the region jump when Sample Start is above Sample End
- #1648 (Low - fixed, not yet verified): The dynamics display draws a curve the device doesn't follow in two cases
- #1649 (Low - fixed, not yet verified): The Tempo Echo's display puts Ping Pong repeats at the wrong times when the two sides differ
- #1702 (Low - fixed, not yet verified): The grain instruments can show grains playing outside the chosen part of the sample
- #1722 (Low - fixed, not yet verified): On the Main track's automation lane the chooser lists Pan under "Devices"

## 100. Panels: readable, scrolling and only edits count (2 Medium, 8 Low)

**Shared fix:** Text is drawn in a colour that stands out and wraps; looking around is no edit.

- #1620 (Medium - fixed, not yet verified): The picked choice of a segmented control becomes unreadable while the pointer is on it
- #1625 (Medium - fixed, not yet verified): Nudging a drum pad's Transpose can jump it by up to two octaves
- #1643 (Low - fixed, not yet verified): The recovery question reads wrongly for one minute, hour or day
- #1645 (Low - fixed, not yet verified): Scrolling a rack's chain list or a sampler's zone list with a trackpad races to the end
- #1646 (Low - fixed, not yet verified): Screen readers can't tell the Drum Synth's pads apart: all twelve are named "Pad"
- #1647 (Low - fixed, not yet verified): Several controls that do nothing in the present mode are still drawn as active, with no reason in the Info View
- #1659 (Low - fixed, not yet verified): Table headings in the PDF manual wrap onto a second line although the page has room
- #1693 (Low - fixed, not yet verified): In the console, a log message with line breaks can overlap the rows around it, or make the list jump while scrolling
- #1723 (Low - fixed, not yet verified): Both crossfade assign buttons of a mixer strip are named "Crossfade B" to screen readers and anything else that reads control names
- #1724 (Low - fixed, not yet verified): A picked track's name plate in the Arrangement stays light blue in every theme

## 93. Panels: everything can be reached (2 Medium, 3 Low)

**Shared fix:** A row that does not fit scrolls; the edge or control under the pointer is the one that acts.

- #1623 (Medium - fixed, not yet verified): Places at the bottom of the browser's sidebar can't be reached when they don't fit
- #1624 (Medium - fixed, not yet verified): Added folders don't show up under Samples, though the Sound Libraries window says they do
- #1629 (Low - fixed, not yet verified): Hiding a filter group from the browser's menu leaves its picked tags active in the count
- #1633 (Low - fixed, not yet verified): The manual's search never looks in the Device Reference
- #1640 (Low - fixed, not yet verified): The MIDI Mappings window asks for a restart that isn't needed

## 86. Script editor (3 Low)

**Shared fix:** The editor keeps the text safe and shows what matters.

- #1635 (Low - fixed, not yet verified): Running a saved script from the list can do nothing without a word
- #1636 (Low - fixed, not yet verified): A newly opened script shows the previous script's result
- #1637 (Low - fixed, not yet verified): The question before replacing a saved script can name a script that doesn't exist

## 90. Copies and stranded comments (10 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1651 (Low - fixed, not yet verified): The Device Reference on GitHub is out of date, though its first lines say it always matches the program
- #1663 (Low - fixed, not yet verified): A test's description stands over the wrong test
- #1677 (Low - fixed, not yet verified): A leftover comment describes the wrong function and says the opposite of what the code does
- #1678 (Low - fixed, not yet verified): The comment "GitHub issue bodies hold 65536 characters" sits behind the end of the `FIRST` lint list, where it makes no sense
- #1712 (Low - fixed, not yet verified): A comment in the Feature Showcase describes a device that isn't there
- #1726 (Low - fixed, not yet verified): The new hosts_any(song) (src/main.rs:372-379, one caller at :345) does what model::has_hosted(song) already does (src/model.rs:4765, through missing::uses_plugins, src/missing.rs:389): both ask whether any track, return or Main holds a hosted plug-in, inside racks and kit returns too
- #1727 (Low - fixed, not yet verified): The same six-frame pointer gesture (move to a point, press, one move, an empty frame, release, an empty frame) is written out four times in new tests: src/arrange.rs:4127-4132, the local closure `flick` at src/arrange.rs:4205-4213, src/view_tests.rs:488-493, and as an event list at src/view_tests.rs:552-554. testui::Harness has drag() (src/testui.rs:136), but that moves in eight steps, so it can't stand in
- #1728 (Low - fixed, not yet verified): a_new_patch_is_where_a_control_goes_back_to (src/playback_tests.rs:746-755) repeats the ten set-up lines of a_plug_ins_control_goes_back_to_its_own_value (src/playback_tests.rs:689-698) line for line: a steady(1) Set with quant 0, a stereo_utility turned into the stand-in plug-in, its first control at 0 picked, an envelope at 0.9 on it in slot 0, fix, Rt::new
- #1729 (Low - fixed, not yet verified): The new a_changing_tempo_leaves_no_jump_in_an_audio_clip builds its tempo lane by hand (src/playback_tests.rs:934-939): a point maker `pt`, and `norm`, which finds a tempo's lane value by trying up to a million values. model::tempo_lane (src/model.rs:952, for tests) takes (beat, BPM, curve) and uses tempo_to_norm
- #1730 (Low - fixed, not yet verified): The doc comment of the new test helper heard_at (src/convert.rs:521-523) says 'placed at `offset` for `len` beats or in a slot', but the function has no `len`: its parameters are c, offset, beats and of

## 73. Tool arguments (4 Low)

**Shared fix:** One argument check on every path, nested values too.

- #1686 (Low - fixed, not yet verified): On the stdio MCP server, a settings tool called with nothing to change still reports success and adds an undo step, so the next `undo` appears to do nothing
- #1687 (Low - fixed, not yet verified): When an assistant adds a clip to a scene slot that already holds one, the old clip is replaced and the answer only says the new one was put there
- #1688 (Low - fixed, not yet verified): `add_clip` ignores `length_bars` when a `scene` is given and does not say so
- #1689 (Low - fixed, not yet verified): `set_clip_notes` drops a `bars` value below 0.25 without saying so and leaves the clip's length as it was, while `add_clip` raises such a value to 0.25

## 103. Assistant and script requests (1 Low)

**Shared fix:** What is asked is what happens: nothing given is ignored or taken for something else.

- #1690 (Low - fixed, not yet verified): Assistants and the control channel are told that Crop Clip and Create Follow Action Chain ran when the picked Session slot is empty and nothing was done

## 95. Tests that fail by chance or only on GitHub (3 Low)

**Shared fix:** A test depends on nothing but what it sets itself.

- #1733 (Low): Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice
- #1734 (Low): The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock
- #1735 (Low): Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock
