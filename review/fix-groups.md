# Fix groups

The open findings of [`ISSUES(103).md`](../ISSUES(103).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-18 UTC: 22 groups with open work (67 open or partly fixed findings), and 9
groups whose findings are all fixed and wait to be verified. 33 grouped findings are fixed and not
yet verified; the fixes made before the groups existed are listed only in the Work list.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (2 High, 6 Medium, 3 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

- #103 (High): The macOS builds are not notarized, so macOS blocks them
- #690 (High): Removing settings at uninstall also deletes recordings and renders that saved Sets still use
- #16 (Medium): The Windows program is not signed, so SmartScreen warns about it
- #342 (Medium - fixed in part, see #559): Installing a newer version gives no update prompt, and the install location is not remembered
- #689 (Medium): A Linux update can delete the program it has just installed when two paths name the same folder
- #692 (Low): Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older
- #559 (Medium - fixed, not yet verified): Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it)
- #558 (Medium - fixed, not yet verified): The Windows installer won't build for a pre-release version
- #428 (Medium - fixed, not yet verified): On macOS, double-clicking a .ablecraft or .als file does not open it
- #567 (Low - fixed, not yet verified): A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged'
- #563 (Low - fixed, not yet verified): The installers call a move between a release and its pre-release an update the wrong way round

## 43. Recording and capture (1 High, 4 Medium)

**Shared fix:** Keep takes and recording state through engine rebuilds and stops, refuse frozen tracks, and key and time recorded notes one way.

- #643 (High): A recording in progress is lost when the output device comes back at another sample rate
- #672 (Medium): The Arm buttons work on frozen tracks, and what is recorded is lost at Unfreeze (#616's fix doesn't cover the buttons)
- #675 (Medium): Stop All Clips, a mapped Stop All and an empty grid pad keep a session slot recording
- #676 (Medium): Two held notes of the same pitch on different channels or ports record as one
- #678 (Medium): Capture MIDI mixes two clocks, so a note held across Play or Stop gets a wrong length

## 41. Notes left sounding after Stop, panic or a mode change (1 High, 2 Medium, 1 Low)

**Shared fix:** Every path that drops held notes also clears the MIDI effects' and instruments' own note state, and live events keep their order.

- #641 (High): After Stop, an Arpeggiator or Note Repeat keeps playing the clip's last keys (#472's fix doesn't cover Stop)
- #655 (Medium): All Sound Off doesn't silence the granular instruments; their release keeps spawning grains (#251's fix doesn't go far enough)
- #677 (Medium): A note held when MIDI Map mode is switched on keeps sounding
- #646 (Low): A quick key tap can hang a note when 64 or more live events wait in one callback

## 44. Consolidate and Freeze renders (1 High, 2 Medium, 1 Low)

**Shared fix:** Render a clean copy of the track (no group, no delay) and carry every envelope and groove into the result.

- #660 (High): Consolidating audio on a track inside a group gives a silent clip, and the sound is lost
- #661 (Medium): Consolidated audio gets the track's Track Delay twice
- #666 (Medium): Consolidate drops every unlinked clip envelope (#154's fix covers only linked ones)
- #667 (Low): Consolidating MIDI clips with different grooves loses the swing (#154's fix covers only matching grooves)

## 46. Imported and collected files (1 High, 3 Medium)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #654 (High): Drum-rack samples missing when a Live Set or .adg opens lose their paths, and saving drops them for good
- #651 (Medium): Export MIDI Clip writes deactivated notes as ordinary notes (#379's fix doesn't cover them)
- #653 (Medium): Live Set arrangement clips with a start marker play from the wrong place (the marker is counted twice)
- #680 (Medium): Collect All and Save takes two different samples with the same name and size as one

## 12. Command line and startup (1 High, 2 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #687 (High): `--bench`, `--profile` or `--stress` followed by a Set name writes the report over the Set
- #688 (Low): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #506 (Low - fixed, not yet verified): A launch whose hand-over write fails takes the single-instance socket from the copy still running

## 33. Plug-in hosting (1 High, 1 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #652 (High): With no saved plug-in list, the first listing loads every plug-in binary on the interface thread, and a hanging plug-in hangs every launch
- #439 (Medium - fixed, not yet verified): The command-line modes can hang on exit after loading a hosted plug-in
- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0

## 45. Edits that break chains, groups and copies (8 Medium)

**Shared fix:** Run every insert, paste, drop and ungroup through the same placement rules (group block, chain order, frozen tracks), and remap ids and curves in full.

- #662 (Medium): A copied track loses any modulator mapped to its own volume or pan
- #663 (Medium): Duplicate Loop on a MIDI clip with Loop off and an End marker adds a half that never plays
- #664 (Medium): Ungroup of a rack can put a MIDI effect after the instrument, where it does nothing (#404's fix doesn't check the order)
- #665 (Medium): Copy, Paste and Duplicate Time straighten bent automation
- #669 (Medium): A sample or clip dropped on a frozen or group track goes in, and is lost at Unfreeze (#282's fix doesn't cover clips)
- #671 (Medium): Group to Drum Kit is offered for a Convolution Reverb and puts an instrument among audio effects
- #673 (Medium): A drop into the empty space for a new track puts the new track inside the last group
- #674 (Medium): Pasting a copied track can land between a group's header and its members, still in its old group (#545's fix doesn't cover paste)

## 6. Interface details (4 Medium, 9 Low)

**Shared fix:** Small per-widget fixes.

- #670 (Medium): Delete or Cut from an Arrangement clip's right-click menu also removes the Ctrl-picked clips
- #685 (Medium): Middle-button panning barely works while the Console or Second Window is open
- #694 (Medium): The Arrangement automation chooser and MIDI mapping reach the wrong control on a plug-in with more than 256 controls (#364's fix doesn't cover them)
- #668 (Low): The take-lanes button in an Arrangement track header does nothing
- #679 (Low): The Clip View's envelope target carries over to a clip on another track
- #681 (Low): The Solo button in an Arrangement track header isn't exclusive like the mixer's
- #682 (Low): The mixer's exclusive Solo leaves return tracks soloed (#275 again)
- #698 (Low): A sound card input plugged in later shows in Settings only after Rescan, not when Settings is reopened (#167's fix)
- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #67 (Medium - fixed, not yet verified): A very long note or clip freezes the editors
- #448 (Low - fixed, not yet verified): The MPE tab builds a curve for every note with expression each frame, visible or not

## 48. Browser: favorites, tags and Show Similar Files (5 Medium, 3 Low)

**Shared fix:** Key favorites and tags by the item, not its display name; share Show Similar Files' cap fairly; group sub-tags once a frame.

- #683 (Medium): Favorites lists only items that are also in 'All', and matches them by name alone
- #695 (Medium): Show Similar Files still leaves out the second and later Places (#639's fix keeps only the own folder and the first Place)
- #684 (Low): With file extensions hidden, Favorites cuts sample names that contain dots
- #686 (Low): A tag you added can't be removed after Show File Extensions is switched (#625's fix covers only showing it)
- #696 (Low): The browser's sub-tag chips search every sub-tag for each main tag, every frame (#168's fix doesn't cover them)
- #168 (Medium - fixed, not yet verified): The browser does work that grows with the square of the list, every frame
- #639 (Medium - fixed, not yet verified): Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix)
- #640 (Medium - fixed, not yet verified): Every Show Similar Files click starts a scan of up to 5,000 samples that can't be stopped (#76's fix)

## 42. Timing edges in playback and renders (3 Medium, 1 Low)

**Shared fix:** Cut renders and follow times at the exact beat, and give delayed effects a tail so they don't rest early.

- #642 (Medium): An export of the Loop range also holds up to 1023 frames from after the loop end
- #644 (Medium): A clip that doesn't loop and has a start or end marker never fires its follow action
- #657 (Medium): The Convolution Reverb and Time Align go to sleep before their delayed sound comes out
- #659 (Low): Stutter Repeat skips the boundary playback starts on, so its first repeat comes one Interval late

## 1. CI workflows (3 Medium, 5 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #691 (Medium): The fix list reports '0 lint findings' when clippy failed only in vendored code (#101 again)
- #693 (Medium): Re-running an older Build run on main cancels the newest commit's build, so that commit gets no release
- #434 (Low - fixed in part, see #565): Deleting a tag can cancel the review run of a branch with the same name
- #634 (Medium - fixed, not yet verified): Re-running an older main run can publish an older commit as the Latest release
- #565 (Low - fixed, not yet verified): Deleting a branch can cancel another branch's review run (#434's fix covers only tags)
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload

## 5. Audio thread: allocations, locks, thread starts and panics (5 Medium, 2 Low)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #645 (Medium): A MIDI Effect Rack, Strum, CC Control and Latch ask for memory on the audio thread (#20 again)
- #656 (Medium): Loading an impulse response into an existing Convolution Reverb rebuilds it under the engine lock, so the audio drops out
- #699 (Low): Syncing the engine still compares every track with every other when it drops removed tracks (#338's fix doesn't cover it)
- #338 (Low - fixed in part, see #699): Syncing the engine searches the old track list once per track, under the lock
- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops
- #593 (Medium - fixed, not yet verified): Every Set hand-over rebuilds the routing plan and Delay Compensation on the audio thread (#20's fix doesn't cover it)

## 37. MCP and scripting: permissions and paths (2 Medium, 1 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #649 (Medium): With Play & navigate permission an assistant can change saved settings through view.info and view.history_panel (#604 again)
- #650 (Medium): An assistant's export length check ignores tempo automation, so a render can take gigabytes of memory
- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source

## 13. Check and tool scripts (1 Medium)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #560 (Medium - fixed in part, see #590): mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again)

## 31. MIDI devices (2 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #647 (Medium): Control-surface and pad-grid lights wait on a full MIDI-out queue while holding the engine lock (#30's fix doesn't cover them)
- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none

## 47. Network Sync transport (1 Medium)

**Shared fix:** Always track the session's transport, and gate only the reaction on Start/Stop Sync.

- #648 (Medium): Turning on Network Sync's Start/Stop Sync while the session plays leaves its transport state stale

## 32. Audio thread: too much work in one block (2 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #658 (Low): A burst of note-ons can overload one String Physics block (#397 again, in another instrument)
- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample

## 49. Proofs and timings that can mislead (2 Low)

**Shared fix:** Make each proof test fail clearly without its fix: relative timings or counts, not tight absolute limits; keep the stress report's timings honest.

- #697 (Low): #168's timing test can pass with the slow tag search put back
- #638 (Low - fixed, not yet verified): The stress report's "Wait before" no longer times freeing the old Set (#299's test)

## 38. Comments, docs and process (1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #329 (Info): The fix commits reached `main` without a pull request

## 40. Desktop registration and single instance (1 Medium, 1 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)
- #609 (Medium - fixed, not yet verified): The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written

## 3. Bad values from files reaching the engine (1 Medium)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good

## Fixed, waiting to be verified

Every finding in these groups is fixed. Each needs a test that fails without its fix, or a
try-out in the app, before it moves to FIXED.md.

