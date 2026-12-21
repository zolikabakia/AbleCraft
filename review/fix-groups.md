# Fix groups

The open findings of [`ISSUES(90).md`](../ISSUES(90).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-20 21:10 UTC: the open, partly fixed and fixed-but-unverified findings of `ISSUES(90).md` in their groups (fix run 1 marked most of them fixed; 70 of those verified and removed, see `FIXED.md`).

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (1 High, 6 Medium, 3 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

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

## 60. Session view: working on several clips at once (3 Medium)

**Shared fix:** One clip selection in the Session view that a box drag fills, a drag moves as a group and Delete removes, each as one Undo step.

- #793 (Medium - fixed, not yet verified): Session view: dragging a box over several clips does not select or highlight them
- #794 (Medium - fixed, not yet verified): Session view: several selected clips cannot be dragged as a group
- #795 (Medium - fixed, not yet verified): Session view: Delete removes only one clip at a time, not the whole selection

## 61. Arrangement view: working on several clips at once (3 Medium)

**Shared fix:** One clip selection in the Arrangement view that a box drag fills, a drag moves as a group and Delete removes, each as one Undo step (#793-795 are the same in the Session view).

- #796 (Medium - fixed, not yet verified): Arrangement view: dragging a box over several clips does not select or highlight them
- #797 (Medium - fixed, not yet verified): Arrangement view: several selected clips cannot be dragged as a group
- #798 (Medium - fixed, not yet verified): Arrangement view: Delete removes only one clip at a time, not the whole selection

## 62. Opening a Set off the window's thread (1 Medium)

**Shared fix:** Read and decode a Set (and an .als) on a worker; the window keeps drawing.

- #799 (Medium - fixed, not yet verified): Opening a Set freezes the window while it loads: the file and every sample in it are read and decoded on the window's thread

## 63. The Windows program as a window program (1 Medium)

**Shared fix:** windows_subsystem = "windows" in release, with AttachConsole for command-line output.

- #800 (Medium - fixed, not yet verified): A command window opens beside AbleCraft on Windows when it is started from the Start menu or a file

## 44. Consolidate and Freeze renders (7 Medium)

**Shared fix:** Render a clean copy of the track (no group, no delay) and carry every envelope and groove into the result.

- #713 (Medium - fixed in part: named, not rendered): Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them
- #752 (Medium - held back): Consolidating warped audio under a tempo lane can freeze the window: each warp pin measures from the range start (#718's fix brought it)
- #761 (Medium - fixed, not yet verified): Stems of a Set with a tempo lane come out at the fixed Set tempo, out of step with the arrangement
- #777 (Medium - fixed, not yet verified): Consolidating audio that starts right on a tempo step renders at the tempo from before the step (#719's fix doesn't cover it)
- #778 (Medium - held back): Consolidating a long dense looping clip still drops whole notes: the first notes use up the note limit (#750 again)
- #779 (Medium - fixed, not yet verified): Separate Stems puts the default audio track's effects, level and routing on every stem
- #783 (Medium - fixed, not yet verified): Bounce to New Track of a split or trimmed arrangement clip renders the clip from its own start, not the piece

## 46. Imported and collected files (1 High)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (2 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #506 (Low - fixed, not yet verified): A launch whose hand-over write fails takes the single-instance socket from the copy still running

## 33. Plug-in hosting (4 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0
- #727 (Medium - fixed in part, held back): The fix for the window going black after a plug-in editor opens or closes works only on Windows
- #737 (Medium - held back): Rescan Plug-Ins loads every plug-in on the interface thread, the known hanging one too, so it can freeze AbleCraft for good (#652 again)
- #739 (Medium - held back): Quitting during the first plug-in scan leaves the bundle being loaded on the skip list for good (#652's fix brought it)
- #788 (Medium - held back): On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own (#727's fix)

## 6. Interface details (4 Medium, 6 Low)

**Shared fix:** Small per-widget fixes.

- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #758 (Medium - held back): Holding Nudge Up or Down takes the engine lock every frame, so the window stutters (#82, #290 again)
- #784 (Low - fixed, not yet verified): Dragging a device by its title lands one place off when the chain holds a device of an unknown kind
- #786 (Low - fixed, not yet verified): After a track is moved or inserted, the Ctrl+click clip selection names clips on other tracks (#546's fix doesn't cover it)
- #787 (Low - fixed, not yet verified): Duplicate Return copies the tracks' sends to the copy but not the other returns' sends
- #789 (Medium - fixed, not yet verified): Arrow keys in the browser get stuck once two visible rows share a name
- #790 (Medium - fixed, not yet verified): Rack chains, device tabs and Multi Sampler zones that don't fit in the panel can't be seen or picked
- #791 (Medium - fixed, not yet verified): Arpeggiate silently deletes chords once the note limit is reached

## 1. CI workflows (1 High, 1 Medium, 3 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #634 (Medium - fixed, not yet verified): Re-running an older main run can publish an older commit as the Latest release
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #732 (High - fixed, not yet verified): The tests run only on Linux, so a release can go out broken on Windows or either Mac

## 5. Audio thread: allocations, locks, thread starts and panics (3 Medium, 1 Low)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops
- #706 (Medium): A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again)
- #765 (Low - held back): After a caught engine panic, Solo stops working until the next sync and every track is heard (#756's fix)

## 37. MCP and scripting: permissions and paths (3 Medium, 2 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source
- #741 (Medium - held back): Commands that did nothing are still reported as done to assistants and the control channel (#496 again)
- #767 (Medium - fixed, not yet verified): An assistant's map_modulator can map a modulator onto itself, onto another modulator, or onto controls the Map menu leaves out
- #768 (Medium - fixed, not yet verified): After an assistant's edit the person's selected device can silently become another device
- #769 (Low - fixed, not yet verified): An assistant can grow the Set without limit while undo keeps 100 full copies of it (#361's caps are per call)

## 13. Check and tool scripts (2 Medium)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #560 (Medium - fixed, not yet verified): mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again)
- #792 (Medium - fixed, not yet verified): mcp-check.py passes even when a call that must be refused is carried out

## 31. MIDI devices (3 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #647 (Medium - fixed in part, see #720): Control-surface and pad-grid lights wait on a full MIDI-out queue while holding the engine lock (#30's fix doesn't cover them)
- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none
- #720 (Medium): After the MIDI-out queue fills once, pad-grid and surface lights keep it full for good and crowd out note output (#647's fix brought it)

## 32. Audio thread: too much work in one block (1 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample

## 38. Comments, docs and process (1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #329 (Info): The fix commits reached `main` without a pull request

## 40. Desktop registration and single instance (1 Medium, 3 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)
- #609 (Medium - fixed, not yet verified): The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written
- #772 (Low - held back): On Windows another account can still take over the hand-over pipe after AbleCraft exits (#126 again)
- #773 (Low - fixed, not yet verified): On Windows, 64 connections to the hand-over pipe that send nothing stop every later hand-over for good

## 3. Bad values from files reaching the engine (2 Medium)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good
- #770 (Medium - fixed, not yet verified): An SFZ file with a huge offset, end or loop_end overflows: a panic in debug builds, the wrong part of the sample in release

## 50. Racks: empty, nested and edited by position (2 Medium)

**Shared fix:** Treat a rack with no chains as a pass-through, read only a rack's own branches, and edit chains and devices by uid.

- #726 (Medium): The rack view edits chains and devices by position, so a chain inserted or removed in the same pass edits the wrong device or panics (#530/#626 again, in racks)
- #764 (Medium - fixed, not yet verified): A rack chain with a plug-in that can't load makes the rack's macros move the wrong devices

## 53. Time edits and frozen tracks (3 Medium)

**Shared fix:** Edits of time and loops treat a frozen track's kept original and a clip's End marker the way Delete and Insert Time do.

- #751 (Medium - held back): Duplicate Loop on a clip that doesn't loop, with its End marker before its length, plays the never-heard part between the halves (#663's fix brought it)
- #780 (Medium - fixed, not yet verified): Insert MIDI Clip still puts a clip on a frozen MIDI track and cuts a hole in its render (#669's fix doesn't cover it)
- #781 (Medium - fixed, not yet verified): Separate Stems and Slice to New MIDI Track on a frozen track's clip switch off the render; Unfreeze doubles the part

## 55. Delay Compensation of sidechain keys (2 Medium)

**Shared fix:** Give every keyed device the lag of the point its own signal is ready, on Main and inside chains and kit returns, counted the way the chain latency counts it.

- #762 (Medium - fixed, not yet verified): With Delay Compensation on, a sidechained effect on the Main track gets its key too early
- #763 (Medium - fixed, not yet verified): A sidechained effect in a rack chain after an External Audio Effect gets its key late by the round trip; one in a kit's return chain gets no lag at all

## 56. Network Sync peers (1 Medium)

**Shared fix:** Take peers and gossip only from local addresses, and send to a gossiped address only once it has answered.

- #766 (Medium - fixed, not yet verified): Network Sync can be used to amplify UDP traffic at a third party

## 57. Sampler playback (1 Medium)

**Shared fix:** Wrap a voice's position inside its loop however far one step moves it.

- #771 (Medium - fixed, not yet verified): A looped zone with a short loop, played well above its root, stops looping and holds one sample value

## 58. Instrument tone: aliasing and crossfades (3 Medium)

**Shared fix:** Keep every partial and table below Nyquist for the note played, and end crossfades when their source runs out.

- #774 (Medium - fixed, not yet verified): With an attack source chosen, Cycle Blend notes dip in level and click right after the attack sample ends
- #775 (Medium - fixed, not yet verified): Electric Piano high notes give an out-of-tune aliased bell tone
- #776 (Medium - fixed, not yet verified): Wavetable Synth and Cycle Blend upper notes alias: no band-limiting

## 59. Recording targets (1 Medium, 1 Low)

**Shared fix:** Record only into armed tracks, and keep each track's take lane pointing at the same take when lanes are removed.

- #782 (Medium - fixed, not yet verified): With Record on, notes are recorded into unarmed MIDI tracks whose Monitor is In
- #785 (Low - fixed, not yet verified): Deleting a take lane while recording sends later notes into the wrong take
