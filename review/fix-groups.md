# Fix groups

The open findings of [`ISSUES(74).md`](../ISSUES(74).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-20 21:10 UTC: the open, partly fixed and fixed-but-unverified findings of `ISSUES(74).md` in their groups (fix run 1 marked most of them fixed; 70 of those verified and removed, see `FIXED.md`).

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (1 High, 7 Medium, 3 Low)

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
- #760 (Medium - fixed, not yet verified): An elevated uninstall of an all-users install offers to delete the admin's AbleCraft settings, not the user's

## 44. Consolidate and Freeze renders (6 Medium)

**Shared fix:** Render a clean copy of the track (no group, no delay) and carry every envelope and groove into the result.

- #713 (Medium - fixed in part: named, not rendered): Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them
- #744 (Medium - fixed, not yet verified): Export Portable Set freezes tracks whose plug-in isn't installed here, into silence, and reports them frozen
- #750 (Medium - fixed, not yet verified): Consolidating a split piece of a long looping clip drops notes: unheard passes before the offset use up the note limit
- #752 (Medium - held back): Consolidating warped audio under a tempo lane can freeze the window: each warp pin measures from the range start (#718's fix brought it)
- #754 (Medium - fixed, not yet verified): Separate Stems switches the original clip off even when some stems failed, so their part of the sound is lost
- #755 (Medium - fixed, not yet verified): Save as Default Set doesn't count its file as written, so a render only the Default Set uses is deleted on exit

## 46. Imported and collected files (1 High, 1 Medium)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update
- #743 (Medium - fixed, not yet verified): A Live Set's Main track always opens at 0 dB and centre pan, whatever level it saved

## 12. Command line and startup (2 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #506 (Low - fixed, not yet verified): A launch whose hand-over write fails takes the single-instance socket from the copy still running

## 33. Plug-in hosting (3 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0
- #727 (Medium - fixed, not yet verified): The fix for the window going black after a plug-in editor opens or closes works only on Windows
- #737 (Medium - held back): Rescan Plug-Ins loads every plug-in on the interface thread, the known hanging one too, so it can freeze AbleCraft for good (#652 again)
- #739 (Medium - held back): Quitting during the first plug-in scan leaves the bundle being loaded on the skip list for good (#652's fix brought it)

## 6. Interface details (2 Medium, 4 Low)

**Shared fix:** Small per-widget fixes.

- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #753 (Medium - fixed, not yet verified): Selecting another track without an edit keeps the old device number, which then names a device on the new track
- #758 (Medium - held back): Holding Nudge Up or Down takes the engine lock every frame, so the window stutters (#82, #290 again)
- #759 (Low - fixed, not yet verified): Add Interval near the top or bottom of the note range adds exact copies of existing notes

## 48. Browser: favorites, tags and Show Similar Files (2 Medium)

**Shared fix:** Key favorites and tags by the item, not its display name; share Show Similar Files' cap fairly; group sub-tags once a frame.

- #168 (Medium - fixed, not yet verified): The browser does work that grows with the square of the list, every frame
- #639 (Medium - fixed, not yet verified): Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix)

## 1. CI workflows (1 High, 1 Medium, 5 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #434 (Low - fixed in part, see #565): Deleting a tag can cancel the review run of a branch with the same name
- #634 (Medium - fixed, not yet verified): Re-running an older main run can publish an older commit as the Latest release
- #565 (Low - fixed, not yet verified): Deleting a branch can cancel another branch's review run (#434's fix covers only tags)
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #732 (High - fixed, not yet verified): The tests run only on Linux, so a release can go out broken on Windows or either Mac

## 5. Audio thread: allocations, locks, thread starts and panics (5 Medium)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops
- #706 (Medium): A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again)
- #735 (Medium - fixed, not yet verified): Changing the thread count during playback rebuilds the routing plan and Delay Compensation in the audio callback
- #746 (Medium - fixed, not yet verified): Cycle Blend's analysis check upgrades every cached sample on the audio thread, so it can free another device's sample there

## 37. MCP and scripting: permissions and paths (3 Medium, 1 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source
- #738 (Medium - fixed, not yet verified): An assistant with only Edit permission can write audio files through Freeze, Bounce and Consolidate
- #740 (Medium - fixed, not yet verified): An assistant's set_clip_notes with bars on an Arrangement clip changes the clip but not how long it plays
- #741 (Medium - held back): Commands that did nothing are still reported as done to assistants and the control channel (#496 again)

## 13. Check and tool scripts (1 Medium)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #560 (Medium - fixed in part, see #590): mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again)

## 31. MIDI devices (4 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #647 (Medium - fixed in part, see #720): Control-surface and pad-grid lights wait on a full MIDI-out queue while holding the engine lock (#30's fix doesn't cover them)
- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none
- #720 (Medium): After the MIDI-out queue fills once, pad-grid and surface lights keep it full for good and crowd out note output (#647's fix brought it)
- #742 (Medium - fixed, not yet verified): An NRPN data entry can be read as an MPE bend-range change

## 32. Audio thread: too much work in one block (1 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample

## 38. Comments, docs and process (1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #329 (Info): The fix commits reached `main` without a pull request

## 40. Desktop registration and single instance (1 Medium, 1 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)
- #609 (Medium - fixed, not yet verified): The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written

## 3. Bad values from files reaching the engine (1 Medium)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good

## 50. Racks: empty, nested and edited by position (2 Medium)

**Shared fix:** Treat a rack with no chains as a pass-through, read only a rack's own branches, and edit chains and devices by uid.

- #726 (Medium): The rack view edits chains and devices by position, so a chain inserted or removed in the same pass edits the wrong device or panics (#530/#626 again, in racks)
- #736 (Medium - fixed, not yet verified): A drum kit's return chains lose their Delay Compensation line on every sync, so editing anything makes them stutter

## 51. Effects reading outside their buffers (1 Medium)

**Shared fix:** Keep every read head inside its buffer for the whole grain or note, not only where it starts.

- #745 (Medium - fixed, not yet verified): A pitched-down Granular Delay grain reads past its delay line and loses its pitch shift partway (#252's guard covers only the grain's start)

## 52. Removed devices leave their targets behind (2 Medium)

**Shared fix:** Every way of removing a device calls `forget_devices` with the ids it removes.

- #747 (Medium - fixed, not yet verified): An instrument swapped in by put_device leaves the old one's automation, envelopes and modulator targets behind (#721's fix doesn't cover it)
- #748 (Medium - fixed, not yet verified): Ungroup on a rack leaves the automation, envelopes and modulators aimed at the rack itself

## 53. Time edits and frozen tracks (2 Medium)

**Shared fix:** Edits of time and loops treat a frozen track's kept original and a clip's End marker the way Delete and Insert Time do.

- #749 (Medium - fixed, not yet verified): Copy, Paste and Duplicate Time leave a frozen track's kept original out of step (#520 covers only Delete and Insert Time)
- #751 (Medium - held back): Duplicate Loop on a clip that doesn't loop, with its End marker before its length, plays the never-heard part between the halves (#663's fix brought it)

## 54. Solo (2 Medium)

**Shared fix:** One rule for what a solo lets through, used by live playback, stems and the mixer's dimming: groups, the tracks feeding them and returns included.

- #756 (Medium - fixed, not yet verified): Soloing a track inside a group silences it, and soloing a group silences the tracks inside
- #757 (Medium - fixed, not yet verified): A return track's Solo button lights up but changes nothing heard
