# Fix groups

The open findings of [`ISSUES(118).md`](../ISSUES(118).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-20 UTC: the open, partly fixed and fixed-but-unverified findings of `ISSUES(118).md` in their groups (#701-734 added; #439, #641-645, #648-651, #654, #660, #687 and #690 verified and removed).

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (1 High, 7 Medium, 3 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

- #103 (High): The macOS builds are not notarized, so macOS blocks them
- #16 (Medium): The Windows program is not signed, so SmartScreen warns about it
- #342 (Medium - fixed in part, see #559): Installing a newer version gives no update prompt, and the install location is not remembered
- #689 (Medium - fixed, not yet verified): A Linux update can delete the program it has just installed when two paths name the same folder
- #692 (Low - fixed, not yet verified): Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older
- #559 (Medium - fixed, not yet verified): Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it)
- #558 (Medium - fixed, not yet verified): The Windows installer won't build for a pre-release version
- #428 (Medium - fixed, not yet verified): On macOS, double-clicking a .ablecraft or .als file does not open it
- #567 (Low - fixed, not yet verified): A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged'
- #563 (Low - fixed, not yet verified): The installers call a move between a release and its pre-release an update the wrong way round
- #733 (Medium - fixed, not yet verified): The macOS builds lack the JIT entitlements, so a plug-in that generates code at runtime fails or crashes

## 43. Recording and capture (4 Medium)

**Shared fix:** Keep takes and recording state through engine rebuilds and stops, refuse frozen tracks, and key and time recorded notes one way.

- #672 (Medium - fixed, not yet verified): The Arm buttons work on frozen tracks, and what is recorded is lost at Unfreeze (#616's fix doesn't cover the buttons)
- #675 (Medium - fixed, not yet verified): Stop All Clips, a mapped Stop All and an empty grid pad keep a session slot recording
- #676 (Medium - fixed, not yet verified): Two held notes of the same pitch on different channels or ports record as one
- #678 (Medium - fixed, not yet verified): Capture MIDI mixes two clocks, so a note held across Play or Stop gets a wrong length

## 41. Notes left sounding after Stop, panic or a mode change (6 Medium, 1 Low)

**Shared fix:** Every path that drops held notes also clears the MIDI effects' and instruments' own note state, and live events keep their order.

- #655 (Medium - fixed, not yet verified): All Sound Off doesn't silence the granular instruments; their release keeps spawning grains (#251's fix doesn't go far enough)
- #677 (Medium - fixed, not yet verified): A note held when MIDI Map mode is switched on keeps sounding
- #646 (Low - fixed, not yet verified): A quick key tap can hang a note when 64 or more live events wait in one callback
- #702 (Medium - fixed, not yet verified): After Stop, or switching Latch off, while a key is down, Latch never lets go of its notes again
- #703 (Medium - fixed, not yet verified): Pitch in 'drop' range mode throws away note-offs, so a note hangs when the range or transpose changes while it is held
- #704 (Medium - fixed, not yet verified): MIDI Echo and Strum time a copy's note-off from the setting at release, so it can come before its note-on and the note hangs
- #714 (Medium - fixed, not yet verified): Stop doesn't silence a One-Shot Sampler hit still in its attack (#242's fix doesn't cover the attack)

## 44. Consolidate and Freeze renders (5 Medium, 1 Low)

**Shared fix:** Render a clean copy of the track (no group, no delay) and carry every envelope and groove into the result.

- #661 (Medium - fixed, not yet verified): Consolidated audio gets the track's Track Delay twice
- #666 (Medium - fixed, not yet verified): Consolidate drops every unlinked clip envelope (#154's fix covers only linked ones)
- #667 (Low - fixed, not yet verified): Consolidating MIDI clips with different grooves loses the swing (#154's fix covers only matching grooves)
- #707 (Medium - fixed, not yet verified): A track whose Audio To goes to another (non-group) track exports a silent stem
- #713 (Medium - fixed, not yet verified): Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them
- #718 (Medium - fixed, not yet verified): Consolidated audio drifts out of time when the tempo changes inside the range

## 46. Imported and collected files (1 High, 5 Medium)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #653 (Medium - fixed, not yet verified): Live Set arrangement clips with a start marker play from the wrong place (the marker is counted twice)
- #680 (Medium - fixed, not yet verified): Collect All and Save takes two different samples with the same name and size as one
- #711 (Medium - fixed, not yet verified): Notes switched off in a Live Set are dropped when it opens, and lost for good at Save
- #712 (Medium - fixed, not yet verified): Clip volume envelopes from a Live Set come in nearly flat
- #715 (Medium - fixed, not yet verified): SFZ loop_mode=one_shot is ignored, so drum SFZ instruments are cut off at note-off
- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (3 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #506 (Low - fixed, not yet verified): A launch whose hand-over write fails takes the single-instance socket from the copy still running
- #731 (Low - fixed, not yet verified): In a linked git worktree, new commits don't update the version the program shows

## 33. Plug-in hosting (1 High, 3 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #652 (High - fixed in part: a hanging plug-in still stops the list): With no saved plug-in list, the first listing loads every plug-in binary on the interface thread, and a hanging plug-in hangs every launch
- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0
- #705 (Medium - fixed, not yet verified): A plug-in inside a rack chain or a drum-kit return opens no editor and its devices get no meter or scope
- #708 (Medium - fixed, not yet verified): During the first plug-in scan the window still freezes when it needs a plug-in, as the scan holds the hosts' registry lock (#652's fix doesn't cover it)
- #727 (Medium - fixed, not yet verified): The fix for the window going black after a plug-in editor opens or closes works only on Windows

## 45. Edits that break chains, groups and copies (13 Medium)

**Shared fix:** Run every insert, paste, drop and ungroup through the same placement rules (group block, chain order, frozen tracks), and remap ids and curves in full.

- #662 (Medium - fixed, not yet verified): A copied track loses any modulator mapped to its own volume or pan
- #663 (Medium - fixed, not yet verified): Duplicate Loop on a MIDI clip with Loop off and an End marker adds a half that never plays
- #664 (Medium - fixed, not yet verified): Ungroup of a rack can put a MIDI effect after the instrument, where it does nothing (#404's fix doesn't check the order)
- #665 (Medium - fixed, not yet verified): Copy, Paste and Duplicate Time straighten bent automation
- #669 (Medium - fixed, not yet verified): A sample or clip dropped on a frozen or group track goes in, and is lost at Unfreeze (#282's fix doesn't cover clips)
- #671 (Medium - fixed, not yet verified): Group to Drum Kit is offered for a Convolution Reverb and puts an instrument among audio effects
- #673 (Medium - fixed, not yet verified): A drop into the empty space for a new track puts the new track inside the last group
- #674 (Medium - fixed, not yet verified): Pasting a copied track can land between a group's header and its members, still in its old group (#545's fix doesn't cover paste)
- #719 (Medium - fixed, not yet verified): Copy and Duplicate Time start with the wrong value when an automation step sits at the range start
- #721 (Medium - fixed, not yet verified): Group to Drum Kit, replacing an instrument and hot-swap leave automation, clip envelopes and modulators aimed at the removed device
- #722 (Medium - fixed, not yet verified): A library MIDI clip dropped on a filled slot replaces its clip without a word, and ignores the row it was dropped on
- #723 (Medium - fixed, not yet verified): Dragging several picked Arrangement clips moves only the grabbed clip's automation
- #724 (Medium - fixed, not yet verified): Capture Scene copies a frozen track's clip into the new row,, and Unfreeze loses it

## 6. Interface details (4 Medium, 11 Low)

**Shared fix:** Small per-widget fixes.

- #670 (Medium - fixed, not yet verified): Delete or Cut from an Arrangement clip's right-click menu also removes the Ctrl-picked clips
- #685 (Medium - fixed, not yet verified): Middle-button panning barely works while the Console or Second Window is open
- #694 (Medium - fixed, not yet verified): The Arrangement automation chooser and MIDI mapping reach the wrong control on a plug-in with more than 256 controls (#364's fix doesn't cover them)
- #668 (Low - fixed, not yet verified): The take-lanes button in an Arrangement track header does nothing
- #679 (Low - fixed, not yet verified): The Clip View's envelope target carries over to a clip on another track
- #681 (Low - fixed, not yet verified): The Solo button in an Arrangement track header isn't exclusive like the mixer's
- #682 (Low - fixed, not yet verified): The mixer's exclusive Solo leaves return tracks soloed (#275 again)
- #698 (Low - fixed, not yet verified): A sound card input plugged in later shows in Settings only after Rescan, not when Settings is reopened (#167's fix)
- #603 (Low - fixed, not yet verified): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #725 (Medium - fixed, not yet verified): The Groove Pool's '1/8T' Base sets a 1/16-triplet grid
- #728 (Low - fixed, not yet verified): A drum pad's FX chips and + button run under its Send A/B boxes, and clicks go to the wrong control
- #729 (Low - fixed, not yet verified): The kit's Chain List drops the pads that don't fit, with no scrolling
- #730 (Low - fixed, not yet verified): The control bar's position and loop fields can read one sixteenth early ('1.4.4' for '2.1.1')

## 48. Browser: favorites, tags and Show Similar Files (4 Medium, 3 Low)

**Shared fix:** Key favorites and tags by the item, not its display name; share Show Similar Files' cap fairly; group sub-tags once a frame.

- #683 (Medium - fixed, not yet verified): Favorites lists only items that are also in 'All', and matches them by name alone
- #695 (Medium - fixed, not yet verified): Show Similar Files still leaves out the second and later Places (#639's fix keeps only the own folder and the first Place)
- #684 (Low - fixed, not yet verified): With file extensions hidden, Favorites cuts sample names that contain dots
- #686 (Low - fixed, not yet verified): A tag you added can't be removed after Show File Extensions is switched (#625's fix covers only showing it)
- #696 (Low - fixed, not yet verified): The browser's sub-tag chips search every sub-tag for each main tag, every frame (#168's fix doesn't cover them)
- #168 (Medium - fixed in part, see #696): The browser does work that grows with the square of the list, every frame
- #639 (Medium - fixed in part, see #695): Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix)

## 42. Timing edges in playback and renders (1 Medium, 1 Low)

**Shared fix:** Cut renders and follow times at the exact beat, and give delayed effects a tail so they don't rest early.

- #657 (Medium - fixed, not yet verified): The Convolution Reverb and Time Align go to sleep before their delayed sound comes out
- #659 (Low - fixed, not yet verified): Stutter Repeat skips the boundary playback starts on, so its first repeat comes one Interval late

## 1. CI workflows (1 High, 3 Medium, 6 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #691 (Medium - fixed, not yet verified): The fix list reports '0 lint findings' when clippy failed only in vendored code (#101 again)
- #693 (Medium - fixed, not yet verified): Re-running an older Build run on main cancels the newest commit's build, so that commit gets no release
- #434 (Low - fixed in part, see #565): Deleting a tag can cancel the review run of a branch with the same name
- #634 (Medium - fixed, not yet verified): Re-running an older main run can publish an older commit as the Latest release
- #565 (Low - fixed, not yet verified): Deleting a branch can cancel another branch's review run (#434's fix covers only tags)
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #732 (High - fixed, not yet verified): The tests run only on Linux, so a release can go out broken on Windows or either Mac
- #734 (Low - fixed, not yet verified): A release can come out without the manual PDF its notes promise

## 5. Audio thread: allocations, locks, thread starts and panics (4 Medium, 2 Low)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #656 (Medium - fixed, not yet verified): Loading an impulse response into an existing Convolution Reverb rebuilds it under the engine lock, so the audio drops out
- #699 (Low - fixed, not yet verified): Syncing the engine still compares every track with every other when it drops removed tracks (#338's fix doesn't cover it)
- #338 (Low - fixed in part, see #699): Syncing the engine searches the old track list once per track, under the lock
- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops
- #706 (Medium): A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again)

## 37. MCP and scripting: permissions and paths (2 Medium, 1 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source
- #709 (Medium - fixed, not yet verified): An assistant can add clips and notes on a frozen track (#362's fix covers only devices)
- #710 (Medium - fixed, not yet verified): run_command file.save reports success to assistants and scripts when the save failed

## 13. Check and tool scripts (1 Medium)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #560 (Medium - fixed in part, see #590): mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again)

## 31. MIDI devices (3 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #647 (Medium - fixed in part, see #720): Control-surface and pad-grid lights wait on a full MIDI-out queue while holding the engine lock (#30's fix doesn't cover them)
- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none
- #720 (Medium): After the MIDI-out queue fills once, pad-grid and surface lights keep it full for good and crowd out note output (#647's fix brought it)

## 32. Audio thread: too much work in one block (2 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #658 (Low - fixed, not yet verified): A burst of note-ons can overload one String Physics block (#397 again, in another instrument)
- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample

## 49. Proofs and timings that can mislead (1 Low)

**Shared fix:** Make each proof test fail clearly without its fix: relative timings or counts, not tight absolute limits; keep the stress report's timings honest.

- #697 (Low - fixed, not yet verified): #168's timing test can pass with the slow tag search put back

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

## 50. Racks: empty, nested and edited by position (2 Medium, 1 Low)

**Shared fix:** Treat a rack with no chains as a pass-through, read only a rack's own branches, and edit chains and devices by uid.

- #701 (Medium - fixed, not yet verified): An Audio Effect Rack with no chains silences its track
- #716 (Low - fixed, not yet verified): A drum rack with a drum rack inside a pad puts the wrong samples on the wrong pads
- #726 (Medium): The rack view edits chains and devices by position, so a chain inserted or removed in the same pass edits the wrong device or panics (#530/#626 again, in racks)

## Fixed, waiting to be verified

Every finding in these groups is fixed. Each needs a test that fails without its fix, or a
try-out in the app, before it moves to FIXED.md.

