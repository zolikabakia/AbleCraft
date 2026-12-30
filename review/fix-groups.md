# Fix groups

The open findings of [`ISSUES(190).md`](../ISSUES(190).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-30 13:36 UTC: every finding of `ISSUES(190).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (4 High, 9 Medium, 6 Low)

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
- #1189 (Medium - fixed, not yet verified): The downloads leave out the licence and credit files that the borrowed code requires
- #1191 (Low - fixed, not yet verified): A source copy that is not its own git repository but sits inside another one gets a wrong version
- #1192 (Low - fixed, not yet verified): The C++ compiler check passes on systems where the build then fails
- #1193 (Low - fixed, not yet verified): Installing from the source folder can record a version the installed program doesn't have

## 46. Imported and collected files (1 High)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (2 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #1086 (Low - fixed, not yet verified): Ctrl+C in the console ends only `ablecraft-cli`, and the AbleCraft it started keeps running unseen

## 33. Plug-in hosting (2 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0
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

## 40. Desktop registration and single instance (1 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)

## 64. Script window (1 Low)

**Shared fix:** one sandboxed script engine behind both the window and the assistant's tools: one undo step, a trial run, limits

- #1045 (Low - fixed, not yet verified; a feature the person asked for): a Script window where the person and the AI write and run the same scripts

## 65. Renders for freeze, bounce, export and consolidate (1 High, 11 Medium, 1 Low)

**Shared fix:** A render takes the live state in (plug-in patches, crossfader, tempo place) and leaves out whatever playback applies again (crossfader, split pan, sends, solo).

- #1046 (High - fixed, not yet verified): Freeze loses a hosted plug-in's unsaved patch, and renders don't use it
- #1047 (Medium - fixed, not yet verified): An exported fade-out jumps back to full level for the tail
- #1048 (Medium - fixed, not yet verified): Freezing, bouncing or consolidating a track assigned to crossfader A or B makes it 3 dB quieter
- #1049 (Medium - fixed, not yet verified): Freezing a track with automated sends bakes the return effects into the audio, and they are heard twice afterwards
- #1050 (Medium - fixed, not yet verified): Freezing or bouncing a looping Session clip whose loop start isn't 0 gives audio that loops at the wrong place
- #1051 (Medium - fixed, not yet verified): A frozen Session clip with a start marker skips its beginning
- #1063 (Low - fixed, not yet verified): Exporting a loop range puts synced LFOs in the wrong phase
- #1064 (Medium - fixed, not yet verified): An export ignores where the crossfader stands
- #1103 (Medium - fixed, not yet verified): An export or freeze loses the Convolution Reverb's sound while one of its controls is automated
- #1122 (Medium - fixed, not yet verified): Consolidate (and Consolidate Time to New Scene) replaces audio with a silent clip while any return track is soloed
- #1123 (Medium - fixed, not yet verified): Consolidating audio clips loses their clip envelopes for device controls, and bakes return effects into the sample when they have a Send envelope
- #1156 (Medium - fixed, not yet verified): Bounce to New Track gives a clip at the wrong speed when the Set's tempo changes over time
- #1162 (Medium - fixed, not yet verified): Paste Bounced Audio of a trimmed or split Arrangement clip pastes the whole source clip

## 70. Audio devices that go away or change (3 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged
- #1053 (Medium - fixed, not yet verified): The audio output isn't reopened when its stream becomes invalid

## 66. Session launch, stop and recording state (1 High, 3 Medium)

**Shared fix:** Stop, launch and scene edits treat a queued, resumed or recording slot like a playing one.

- #1054 (Medium - fixed, not yet verified): Launching a scene doesn't cancel a clip that is only waiting to start
- #1055 (Medium - fixed, not yet verified): Stop All Clips leaves clips that start anyway
- #1056 (Medium - fixed, not yet verified): A track's own Back to Arrangement button is undone by the next Play if it is pressed while stopped
- #1141 (High - fixed, not yet verified): Inserting, deleting or otherwise moving scene rows while an audio track records into a Session slot puts the take in the wrong slot, and it can replace another clip

## 67. Delay Compensation for keys and cue (2 Low)

**Shared fix:** Work the lags out again whenever order or routing changes, and use them on every path.

- #1057 (Low - fixed, not yet verified): A sidechained effect can keep the wrong key delay after devices are moved on its track
- #1071 (Low - fixed, not yet verified): A cued track inside a group is heard too early on a separate cue output when the group has devices with latency

## 68. Notes and controllers in the engine (1 High, 2 Medium, 5 Low)

**Shared fix:** Every note that starts gets its end on every path, and controller state follows the devices.

- #1058 (Medium - fixed, not yet verified): An Envelope MIDI modulator never releases again after Stop is pressed while a note sounds
- #1062 (Medium - fixed, not yet verified): Long notes end at the wrong time when the tempo changes while they sound
- #1065 (Low - fixed, not yet verified): A note can hang when a MIDI effect rack's key zone is edited while the note is held
- #1066 (Low - fixed, not yet verified): CC Control, MPE Control and MIDI Monitor do nothing inside a rack
- #1067 (High - fixed, not yet verified): Pressing Stop can crash AbleCraft after an instrument has failed
- #1070 (Low - fixed, not yet verified): A new instrument never gets CC Control's settings
- #1072 (Low - fixed, not yet verified): Switching a track off with its Track Activator doesn't silence a hardware synth it plays
- #1120 (Low - fixed, not yet verified): A controller's NRPN data can change the pitch-bend range

## 69. MIDI clock and bar position (2 Medium, 1 Low)

**Shared fix:** Clock, Song Position and plug-in transport follow the real beat and the signature in force.

- #1059 (Medium - fixed, not yet verified): Hardware following MIDI clock starts early during a count-in
- #1060 (Low - fixed, not yet verified): Hardware following MIDI clock runs up to a sixteenth behind when playback starts or jumps between sixteenths
- #1061 (Medium - fixed, not yet verified): Plug-ins and bar-synced effects get the wrong bar after a time signature change

## 71. Per-block work and modulation (2 Medium)

**Shared fix:** No allocation per block; modulators add to the value in force.

- #1068 (Medium - fixed, not yet verified): Playing a clip with note expression asks for memory on the audio thread every block
- #1069 (Medium - fixed, not yet verified): A modulator cancels the automation of the control it is mapped to, and two modulators on one control don't add up

## 72. Scripts: limits and isolation (4 High, 6 Medium, 1 Low)

**Shared fix:** A run is bounded in memory, stack and time, touches none of the live state, and applies only to the Set and selection it started from.

- #1073 (High - fixed, not yet verified): A script can crash AbleCraft with a native stack overflow, losing unsaved work
- #1074 (High - fixed, not yet verified): A small script can make AbleCraft use up all the computer's memory, despite the 64 MB script limit
- #1075 (Medium - fixed, not yet verified): A trial run of a script can change the person's state, although it needs only the Read only level and is never asked about
- #1078 (Medium - fixed, not yet verified): A script can freeze the window for up to 10 seconds, and Stop can't be clicked
- #1139 (High - fixed, not yet verified): A script that is still running when another Set is opened replaces that new Set with the old one when it ends
- #1159 (Low - fixed, not yet verified): A script's time edit (Insert, Delete or Paste Time) can be undone on frozen tracks when the script is applied
- #1160 (Medium - fixed, not yet verified): A script that ends while the person is holding a drag replaces the Set under that drag
- #1161 (Medium - fixed, not yet verified): In a script, a command run after a tool edit can act on a different clip or track from the one selected
- #1167 (High - fixed, not yet verified): The Allow window can show one script and run another
- #1168 (Medium - fixed, not yet verified): When a script ends, the person's view and selection jump back to where they were when it started
- #1169 (Medium - fixed, not yet verified): What a script did is judged by how many messages it collected, not by whether the Set changed

## 73. Tool arguments (2 Medium)

**Shared fix:** One argument check on every path; unknown names and modes are refused.

- #1076 (Medium - fixed, not yet verified): A script call with a misspelt or missing setting is accepted, and `set_clip_notes` then erases the clip's notes
- #1077 (Medium - fixed, not yet verified): An unknown `mode` silently does the more destructive thing

## 74. Network Sync and assistant connection (2 Medium, 2 Low)

**Shared fix:** State kept beside a connection is reset with it; one helper names the program.

- #1079 (Medium - fixed, not yet verified): Switching Network Sync back on while playing can stop playback
- #1080 (Medium - fixed, not yet verified): On Linux, the assistant setup copied from Settings > MCP stops working when AbleCraft runs from its AppImage
- #1082 (Low - fixed, not yet verified): `wait_for_change` can miss the person pressing Play or Stop
- #1083 (Low - fixed, not yet verified): `set_info` gives a wrong song length for a Set with tempo automation

## 75. Frozen tracks (1 High, 1 Medium, 1 Low)

**Shared fix:** One rule for arming, recording and saving a frozen track.

- #1081 (Medium - fixed, not yet verified): A Mackie Control's Rec button can arm a frozen track or a group, which the on-screen buttons and the Arm shortcut don't allow (#616 and #672 don't cover it)
- #1140 (High - fixed, not yet verified): Freezing an armed track leaves it armed, with no Arm button shown to switch it off, and what it then records is lost
- #1165 (Low - fixed, not yet verified): Save as Default Track on a frozen track saves an empty audio track as the default

## 76. Plug-in hosting (2 Medium)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1084 (Medium - fixed, not yet verified): During Rescan, a loaded VST3 plug-in from a Set made on another system still reads as missing and its controls stop working (#912's fix doesn't cover it)
- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes

## 78. SFZ and SoundFont playback rules (6 Medium, 1 Low)

**Shared fix:** Read the opcodes and levels as the format says.

- #1087 (Medium - fixed, not yet verified): An SFZ instrument that defines the same #define name again plays every part with the first value
- #1088 (Medium - fixed, not yet verified): SFZ instruments with keyswitches or controller-switched layers play all their articulations at once
- #1089 (Medium - fixed, not yet verified): A region's own `key=` is ignored when its group, master or global sets `lokey`/`hikey`
- #1097 (Low - fixed, not yet verified): An SFZ region switched off with `end=-1` plays its whole sample
- #1098 (Medium - fixed, not yet verified): A huge file named `.sf2` is read whole into memory before anything checks it
- #1101 (Medium - fixed, not yet verified): Sampled instruments that should die away while a key is held ring on at full level instead
- #1102 (Medium - fixed, not yet verified): SFZ instruments that rely on the loop stored in their WAV files don't loop properly

## 79. Files keep everything and say what is missing (1 High, 3 Medium, 1 Low)

**Shared fix:** Save the whole device or refuse; report what was left out.

- #1090 (High - fixed, not yet verified): Save Preset on a Multi Sampler, drum kit, rack or hosted plug-in says it saved, but the file lacks what makes the sound
- #1091 (Medium - fixed, not yet verified): A `.ackit` kit whose samples are missing or unreadable loads with those pads empty and says nothing
- #1092 (Medium - fixed, not yet verified): Export Portable Set always ends with 'every sample is in its folder', even when samples were missing or couldn't be copied
- #1095 (Medium - fixed, not yet verified): A Set double-clicked while AbleCraft is closing can be lost
- #1096 (Low - fixed, not yet verified): A Live Set's arrangement loop shorter than one beat opens as a one-beat loop

## 80. Audio to notes, grooves and tempo lanes (4 Medium, 5 Low)

**Shared fix:** Use the clip as it is heard: warp, tempo lane, transpose, gain, groove origin.

- #1093 (Medium - fixed, not yet verified): Convert Melody / Harmony to MIDI gives notes at the file's pitch, not the pitch heard, when the audio clip is transposed
- #1094 (Low - fixed, not yet verified): A melody's repeated notes can overlap each other after Convert Melody
- #1099 (Medium - fixed, not yet verified): Extract Groove takes the wrong feel from an audio clip that is warped or doesn't start at the file's beginning
- #1100 (Low - fixed, not yet verified): Groove Pool's Global Amount above 100 % does nothing to MIDI clips' timing
- #1129 (Low - fixed, not yet verified): Slice to New MIDI Track ignores the clip's Gain, Transpose and Detune, so the slices play at another level and pitch than the clip
- #1130 (Low - fixed, not yet verified): Consolidating MIDI clips that share a groove can move the swing to the wrong steps
- #1131 (Low - fixed, not yet verified): Consolidate squeezes a note's expression curves when the note is cut at the loop's turn or the clip's end
- #1133 (Medium - fixed, not yet verified): Slice to New MIDI Track cuts the wrong stretch of an unwarped Arrangement clip when the Set has a tempo lane
- #1134 (Medium - fixed, not yet verified): Recording audio while a tempo lane plays trims and places the take wrongly

## 81. Filters, crossovers and tuning in devices (7 Medium)

**Shared fix:** Account for filter phase and loop delay.

- #1104 (Medium - fixed, not yet verified): Switching a band off in the Three-Band EQ hardly removes it, and Three-Band Dynamics (src/fx3.rs:596) barely controls its low band
- #1106 (Medium - fixed, not yet verified): String Physics rings on after the key is let go, and Damping does almost nothing
- #1107 (Medium - fixed, not yet verified): The Spectral Resonator doesn't ring at the pitch it is set to
- #1108 (Medium - fixed, not yet verified): String Physics plays flat, more so the lower Brightness is and the higher the note
- #1109 (Medium - fixed, not yet verified): The Resonators ring out of tune on higher notes, and Color changes their pitch
- #1110 (Medium - fixed, not yet verified): Switching Grain Studio's Filter off almost silences it when the filter type is HP 12 or BP 12
- #1111 (Medium - fixed, not yet verified): Bass Mono in the Stereo Utility leaves most of the bass in stereo

## 82. Voices, tails and state in devices (2 Medium, 7 Low)

**Shared fix:** Carry state across changes, report tails, fade voices, scale by velocity.

- #1105 (Medium - fixed, not yet verified): Velocity does nothing on the Hi-Hat, Cymbal and Clap Synths, and nothing on the Snare Synth's noise
- #1112 (Medium - fixed, not yet verified): The Stereo Widener's delayed right side can be lost after a short sound, then come out later in the wrong place (#657 again, in other devices)
- #1114 (Low - fixed, not yet verified): Turning Freeze off in Spectral Delay replays old sound from before the freeze
- #1115 (Low - fixed, not yet verified): Auto Filter's synced Random LFO can skip a step and hold one value for two cycles
- #1116 (Low - fixed, not yet verified): Stutter Repeat starts a repeat off its grid when the song loop jumps back
- #1117 (Low - fixed, not yet verified): The Drum Sampler Kit cuts ringing hits with a click (#242 again, in another device)
- #1118 (Low - fixed, not yet verified): Spectral Delay's Tilt and Spray stop working properly at long Delay Times
- #1119 (Low - fixed, not yet verified): The Wavetable Synth lets part of its sound past the filter and the velocity
- #1121 (Low - fixed, not yet verified): A long held Cycle Blend note in Loop mode drifts in speed and finally stops moving

## 83. Song model checks and references (7 Medium, 3 Low)

**Shared fix:** Range-check what files hold; follow references and switched-off notes everywhere.

- #1113 (Low - fixed, not yet verified): Three note tools treat switched-off notes as if they were playing
- #1124 (Medium - fixed, not yet verified): A damaged or hostile Set file can still send infinite levels to the engine and the mix
- #1125 (Medium - fixed, not yet verified): A deactivated note still bends the notes that are playing
- #1126 (Medium - fixed, not yet verified): A duplicated or pasted group with a frozen track in it keeps that track's sidechain on the original group's tracks
- #1127 (Medium - fixed, not yet verified): Soloing a MIDI track that plays another track's instrument gives silence
- #1132 (Low - fixed, not yet verified): Ungrouping a rack that is switched off turns its effects on without a word
- #1135 (Low - fixed, not yet verified): A warped Multi Sampler zone can take its tempo from a folder's name instead of the sample's
- #1136 (Medium - fixed, not yet verified): A Set slower than 60 or faster than 240 BPM changes speed as soon as it gets a tempo lane
- #1137 (Medium - fixed, not yet verified): With Tempo Follower on, the Set can stay at a wrong tempo although the beat is heard clearly
- #1177 (Medium - fixed, not yet verified): Extract Chain puts its new track in the wrong place when groups are involved

## 84. Selection, clipboard and paste (11 Medium, 2 Low)

**Shared fix:** Act on exactly what is picked and paste where the mark is.

- #1128 (Medium - fixed, not yet verified): After an end track of an Arrangement time selection is moved, the selection grows over tracks that were never selected
- #1138 (Low - fixed, not yet verified): The Navigate menu's Previous and Next can select a track that isn't shown
- #1142 (Medium - fixed, not yet verified): Cutting several picked Arrangement clips with Ctrl+X removes them all but keeps only one to paste
- #1148 (Medium - fixed, not yet verified): Delete can remove a locator picked earlier instead of the track or device picked since
- #1149 (Medium - fixed, not yet verified): A sample dropped in the empty band under the Arrangement's tracks makes a new track, but its clip goes into a Session slot instead of onto the timeline
- #1152 (Medium - fixed, not yet verified): Pasted notes ignore the insert mark set in the note editor
- #1153 (Medium - fixed, not yet verified): A clip pasted into the Arrangement can land away from the insert marker
- #1154 (Medium - fixed, not yet verified): Pasting a clip in the Session View with a track title picked puts it into the Arrangement, out of sight
- #1155 (Medium - fixed, not yet verified): The Copy, Cut and Duplicate shortcuts shown in the device and track menus do not work on a picked device or track title
- #1157 (Medium - fixed, not yet verified): Copy to Arrangement gives a clip that does not loop the wrong length when it has an End marker
- #1158 (Low - fixed, not yet verified): A pasted clip can play with another groove than the one it was copied with
- #1164 (Medium - fixed, not yet verified): With several tracks picked, Delete, Cut, Copy and Duplicate in the track menu act only on the one right-clicked, although right-clicking keeps them all picked
- #1176 (Medium - fixed, not yet verified): A Rename dialog left open while a Set finishes loading renames something in the new Set

## 85. Note, envelope and marker editing (6 Medium, 3 Low)

**Shared fix:** Handles win over backgrounds, drags keep their mode, nothing counts as an edit unless it changed.

- #1143 (Medium - fixed, not yet verified): Double-clicking a warp marker does not remove it, although its hint says it does
- #1144 (Medium - fixed, not yet verified): Letting go of Alt before the mouse button while bending a clip envelope makes an unrelated point jump to the pointer
- #1145 (Low - fixed, not yet verified): The playhead over an unlinked clip envelope shows the wrong place
- #1146 (Medium - fixed, not yet verified): With several Arrangement clips picked, a click outside the notes, or on the open clip's own note, can switch the editor to another clip
- #1147 (Medium - fixed, not yet verified): Moving several notes with the arrow keys flattens a chord or phrase at the edge of the range, and moving back does not restore it
- #1150 (Medium - fixed, not yet verified): A note being heard from the note editor can sound without end when the editor goes away
- #1151 (Medium - fixed, not yet verified): Capture MIDI loses the notes that are still held when it is pressed
- #1163 (Low - fixed, not yet verified): Add Point Here on an automation lane puts the point under the menu item instead of where the person right-clicked
- #1166 (Low - fixed, not yet verified): Actions that change nothing still add an undo step, mark the Set modified and clear Redo

## 86. Script editor (3 Medium, 3 Low)

**Shared fix:** The editor keeps the text safe, shows errors where they are, and works the same popped out.

- #1170 (Medium - fixed, not yet verified): Ctrl+C, Ctrl+X and Ctrl+V do nothing in the popped-out Script window
- #1171 (Medium - fixed, not yet verified): Output that contains line breaks breaks the Script window's output list
- #1172 (Low - fixed, not yet verified): The error message pops up on the wrong line
- #1173 (Low - fixed, not yet verified): The red error mark stays at its old line number after the script is changed, so it points at innocent code
- #1174 (Medium - fixed, not yet verified): Unsaved script text is thrown away without a question
- #1175 (Low - fixed, not yet verified): Some scripts listed in the Saved menu can't be opened, or open a different file

## 87. Everything listed can be reached and loaded (3 Medium)

**Shared fix:** One helper turns a file or chip into what it is, by identity and type.

- #1178 (Medium - fixed, not yet verified): Presets, grooves, tunings and Sets in a folder added to the browser can't be loaded
- #1179 (Medium - fixed, not yet verified): The browser's All section hides samples that share a file name
- #1180 (Medium - fixed, not yet verified): Clicking an effect on a drum kit's return chain does nothing while the Pad Panel is hidden

## 88. Checks that measure or pass on nothing (4 Low)

**Shared fix:** A check that has nothing to compare or play fails or says so.

- #1181 (Low - fixed, not yet verified): `--profile` reports the sample instruments as costing almost nothing
- #1182 (Low - fixed, not yet verified): An empty ABLECRAFT_WRITE_GOLDEN_ONLY turns the device sound test off and it still passes
- #1183 (Low - fixed, not yet verified): After a shallow clone is made whole, the program keeps showing Cargo.toml's base version
- #1194 (Low - fixed, not yet verified): The MCP check can still hang for good when AbleCraft stops answering

## 89. Release publishing (2 Medium, 1 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1186 (Medium - fixed, not yet verified): Re-running a release that was interrupted can report success while the release stays hidden
- #1190 (Medium - fixed, not yet verified): One failed GitHub API call leaves the newest build not marked Latest, with no message

## 90. Copies and stranded comments (10 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1195 (Low - fixed, not yet verified): Two doc comments from the latest fixes sit on the wrong item. single.rs:524-526 describes read_handover (line 533, now without a doc) but sits on the test-only static READ_BEGAN added for #1035; transform.rs:638-639 describes generators_stop_at_their_limits (line 664, now without a doc) but sits on chop_and_ornament_stop_at_the_limit added for #1040
- #1196 (Low - fixed, not yet verified): with_includes repeats parse's #define reading, its limits and its longest-name-first order
- #1197 (Low - fixed, not yet verified): The Script window copies the Console's pop-out window shell and its Pop Out/Dock and close buttons. script_window (scripteditor.rs:142-158) matches console_window (console.rs:181-197) except for id, title, sizes and the contents called; the right-hand button block (scripteditor.rs:179-187) matches the one in console_contents apart from its hint texts
- #1198 (Low - fixed, not yet verified): The Script window's two test modules each define app_with_set and output. scripteditor.rs:417-430 repeats scriptview.rs:578-588 and 607-609; output is identical and app_with_set differs only in having one MIDI track instead of two
- #1199 (Low - fixed, not yet verified): The held-Nudge test writes out the 'another thread holds the engine's lock' code that frame_while_locked in the same module already has. dialogs.rs:1363-1371 repeats dialogs.rs:1305-1313 line for line, and both end with the same release and join
- #1200 (Low - fixed, not yet verified): The first two install.sh tests build the same fake download folder and run the script with the same Command set-up. desktop.rs:345-357 repeats desktop.rs:301-316 (folders, install.sh, the two desktop files, the icon, the program and its mode), and both run closures set the same HOME, XDG and stdin options and the same success check
- #1201 (Low - fixed, not yet verified): Eight stranded doc paragraphs in the engine and sound code sit on the wrong item
- #1202 (Low - fixed, not yet verified): Four doc paragraphs are left over from older code and describe nothing that follows. engine.rs:1882-1884 (a rack switched off lets go) sits on chain_note_offs, though let_go (1960) has its own doc saying this; engine.rs:5561-5562 describes chain_rt keeping `old` devices, which its next paragraph replaced with `pool`; app.rs:716-717 is an older version of the bottom_hidden_info text right below it; controlbar.rs:1224 says bbs_text draws a field, but it only returns text and the drawing is bbs_field (145), which has its own doc
- #1203 (Low - fixed, not yet verified): About 20 stranded doc paragraphs in the interface, file, model and MCP code sit on the wrong item
- #1204 (Low - fixed, not yet verified): Eleven stranded doc paragraphs sit on the wrong test item
