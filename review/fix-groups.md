# Fix groups

The open findings of [`ISSUES(53).md`](../ISSUES(53).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-30 16:37 UTC: every finding of `ISSUES(53).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (4 High, 8 Medium, 3 Low)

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

## 40. Desktop registration and single instance (1 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)

## 64. Script window (1 Low)

**Shared fix:** one sandboxed script engine behind both the window and the assistant's tools: one undo step, a trial run, limits

- #1045 (Low - fixed, not yet verified): a Script window where the person and the AI write and run the same scripts

## 65. Renders for freeze, bounce, export and consolidate (1 High, 1 Medium, 1 Low)

**Shared fix:** A render takes the live state in (plug-in patches, crossfader, tempo place) and leaves out whatever playback applies again (crossfader, split pan, sends, solo).

- #1046 (High - fixed, not yet verified): Freeze loses a hosted plug-in's unsaved patch, and renders don't use it
- #1048 (Medium - fixed, not yet verified): Freezing, bouncing or consolidating a track assigned to crossfader A or B makes it 3 dB quieter
- #1063 (Low - fixed, not yet verified): Exporting a loop range puts synced LFOs in the wrong phase

## 70. Audio devices that go away or change (2 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged

## 68. Notes and controllers in the engine (1 Low)

**Shared fix:** Every note that starts gets its end on every path, and controller state follows the devices.

- #1066 (Low - fixed, not yet verified): CC Control, MPE Control and MIDI Monitor do nothing inside a rack

## 72. Scripts: limits and isolation (1 Medium)

**Shared fix:** A run is bounded in memory, stack and time, touches none of the live state, and applies only to the Set and selection it started from.

- #1075 (Medium - fixed, not yet verified): A trial run of a script can change the person's state, although it needs only the Read only level and is never asked about

## 73. Tool arguments (1 Medium)

**Shared fix:** One argument check on every path; unknown names and modes are refused.

- #1076 (Medium - fixed, not yet verified): A script call with a misspelt or missing setting is accepted, and `set_clip_notes` then erases the clip's notes

## 74. Network Sync and assistant connection (1 Medium)

**Shared fix:** State kept beside a connection is reset with it; one helper names the program.

- #1080 (Medium - fixed, not yet verified): On Linux, the assistant setup copied from Settings > MCP stops working when AbleCraft runs from its AppImage

## 75. Frozen tracks (1 Medium)

**Shared fix:** One rule for arming, recording and saving a frozen track.

- #1081 (Medium - fixed, not yet verified): A Mackie Control's Rec button can arm a frozen track or a group, which the on-screen buttons and the Arm shortcut don't allow (#616 and #672 don't cover it)

## 76. Plug-in hosting (2 Medium)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1084 (Medium - fixed, not yet verified): During Rescan, a loaded VST3 plug-in from a Set made on another system still reads as missing and its controls stop working (#912's fix doesn't cover it)
- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes

## 79. Files keep everything and say what is missing (1 High)

**Shared fix:** Save the whole device or refuse; report what was left out.

- #1090 (High - fixed, not yet verified): Save Preset on a Multi Sampler, drum kit, rack or hosted plug-in says it saved, but the file lacks what makes the sound

## 80. Audio to notes, grooves and tempo lanes (1 Low)

**Shared fix:** Use the clip as it is heard: warp, tempo lane, transpose, gain, groove origin.

- #1208 (Low): Extract Groove misses a hit exactly at the start of the clip

## 84. Selection, clipboard and paste (1 Medium, 2 Low)

**Shared fix:** Act on exactly what is picked and paste where the mark is.

- #1164 (Medium - fixed, not yet verified): With several tracks picked, Delete, Cut, Copy and Duplicate in the track menu act only on the one right-clicked, although right-clicking keeps them all picked
- #1206 (Low): The note editor's insert mark stays when another clip is shown, so pasted notes can land past a shorter clip's end
- #1207 (Low): An assistant's edit lets go of the locator the person picked

## 88. Checks that measure or pass on nothing (1 High)

**Shared fix:** A check that has nothing to compare or play fails or says so.

- #1205 (High - fixed, not yet verified): A new test fails on every Windows checkout with CRLF line endings, so the Windows CI job is red and no release is made

## 89. Release publishing (1 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand

## 90. Copies and stranded comments (1 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1209 (Low): A doc line about Audio Quantize sits on another test
