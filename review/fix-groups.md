# Fix groups

The open findings of [`ISSUES(62).md`](../ISSUES(62).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-20 21:10 UTC: the open, partly fixed and fixed-but-unverified findings of `ISSUES(62).md` in their groups (fix run 1 marked most of them fixed; 70 of those verified and removed, see `FIXED.md`).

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

## 44. Consolidate and Freeze renders (1 Medium)

**Shared fix:** Render a clean copy of the track (no group, no delay) and carry every envelope and groove into the result.

- #713 (Medium - fixed in part: named, not rendered): Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them

## 46. Imported and collected files (1 High)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (2 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #506 (Low - fixed, not yet verified): A launch whose hand-over write fails takes the single-instance socket from the copy still running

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

## 1. CI workflows (1 High, 1 Medium, 3 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #634 (Medium - fixed, not yet verified): Re-running an older main run can publish an older commit as the Latest release
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #732 (High - fixed, not yet verified): The tests run only on Linux, so a release can go out broken on Windows or either Mac

## 5. Audio thread: allocations, locks, thread starts and panics (2 Medium)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops

## 37. MCP and scripting: permissions and paths (1 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source

## 31. MIDI devices (1 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none

## 32. Audio thread: too much work in one block (1 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample

## 38. Comments, docs and process (1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #329 (Info): The fix commits reached `main` without a pull request

## 40. Desktop registration and single instance (1 Medium, 2 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)
- #609 (Medium - fixed, not yet verified): The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written
- #772 (Low - fixed in part, held back): On Windows another account can still take over the hand-over pipe after AbleCraft exits (#126 again)

## 3. Bad values from files reaching the engine (1 Medium)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good


## 60. Transport and nested MIDI racks (4 Medium)

**Shared fix:** the engine keeps what the user queued: a Stop or launch pending when the transport stops, and a MIDI Effect Rack's notes inside a chain

- #801 (Medium - fixed, not yet verified): A clip already stopped (its Stop queued) starts again on the next Play
- #802 (Medium - fixed, not yet verified): A MIDI Effect Rack inside another rack's chain doesn't change the notes
- #804 (Medium - fixed, not yet verified): MCP transport stop with a bar, sent while stopped, puts the playhead at bar 0
- #805 (Medium - fixed, not yet verified): Play From Insert Marker plays from the Set's start when pressed while stopped

## 61. Network Sync from outside the local network (1 Medium, held back)

**Shared fix:** a packet from outside the local network changes nothing: no tempo, transport or peer change

- #803 (Medium - open, held back: #26 again): A Network Sync packet from any internet address still changes the tempo and starts or stops the transport

## 62. Hand-over and sampler voices (3 Medium)

**Shared fix:** act only on what is complete and still the same: an acknowledged hand-over, a voice's own zone

- #806 (Medium - fixed, not yet verified): A Set can open twice: a hand-over cut off partway is opened without an acknowledgement, and the new launch opens it too
- #807 (Medium - open, held back: #510 again): A held Multi Sampler note jumps to another slice when zones sharing one sample are deleted or reordered
- #808 (Medium - open): The Drum Sampler Kit can panic on the audio thread when a pad's right channel is shorter than its left

## 63. Editing commands that leave the Set half-changed (4 Medium)

**Shared fix:** an edit either finishes whole or puts everything back; new tracks and lanes start neutral; bent tempo keeps its bend

- #809 (Medium - fixed, not yet verified): Separate Stems that fails partway says nothing changed, but track names and the picked clips have moved
- #810 (Medium - open, waits for the person): Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices
- #811 (Medium - fixed, not yet verified): Paste Time into a track with no lane for a pasted target ramps after the piece
- #812 (Medium - fixed, not yet verified): Consolidating audio under a bent tempo segment renders at a straightened tempo

## 64. Multi-clip picks in Session and Arrangement (5 Medium, held back)

**Shared fix:** one pick state per view: cleared by a single click or a view switch, moved as a whole, refused on frozen tracks, and covering folded groups' members

- #813 (Medium - open, held back): Moving a picked block of Session clips while one plays hands the play state along the block
- #814 (Medium - open, held back): An old Shift block of Session slots comes back when its last slot is clicked again
- #815 (Medium - open, held back): Session block moves and deletes change clips on frozen tracks
- #816 (Medium - open, held back): Delete in the Arrangement deletes a Session block that is no longer shown
- #817 (Medium - open, held back): A time selection over a folded group shows its members' clips selected, but Delete and moves leave them

## 65. CraftLibs press targets (1 Medium, 1 Low)

**Shared fix:** a press target keeps what the old `ui.interact` call said: disabled stays disabled, and each target has its own name and state

- #818 (Medium - fixed, not yet verified): A greyed-out button still takes clicks and reads as enabled
- #819 (Low - fixed, not yet verified): Every Chorus mode button is named "High-pass on what goes into the chorus" for screen readers

## 66. The torture run (1 Medium, 1 Low)

**Shared fix:** the stress run edits as the app does and cleans up after itself, failed or not

- #820 (Medium - fixed, not yet verified): The stress and torture runs remove and move devices without the app's cleanup
- #821 (Low - fixed, not yet verified): A failed torture round leaves its export threads running and deletes the folder they write into
