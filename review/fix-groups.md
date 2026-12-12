# Fix groups

The open findings of [`ISSUES(96).md`](../ISSUES(96).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-12 UTC: 13 groups with open work (53 open or partly fixed findings), and 10
groups whose findings are all fixed and wait to be verified. 37 grouped findings are fixed and not
yet verified; the fixes made before the groups existed are listed only in the Work list.

Groups with open work are listed by their highest open priority, then by how much is open.

## 1. CI workflows (1 Medium, 7 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #634 (Medium): Re-running an older main run can publish an older commit as the Latest release
- #635 (Low): The Review run fails on every Dependabot branch
- #637 (Low): The release job's checkout leaves its write token on disk (#429 again)
- #565 (Low - fixed, not yet verified): Deleting a branch can cancel another branch's review run (#434's fix covers only tags)
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #434 (Low - fixed in part, see #565): Deleting a tag can cancel the review run of a branch with the same name

## 2. Release packaging (1 High, 5 Medium, 5 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

- #631 (Low): The Linux install script writes a broken menu entry when the install folder's path holds %
- #632 (Low): The Linux install script can't find a build made with CARGO_TARGET_DIR
- #633 (Low): The Linux install script ignores an option it doesn't know and installs anyway
- #567 (Low - fixed, not yet verified): A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged'
- #563 (Low - fixed, not yet verified): The installers call a move between a release and its pre-release an update the wrong way round
- #559 (Medium - fixed, not yet verified): Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it)
- #558 (Medium - fixed, not yet verified): The Windows installer won't build for a pre-release version
- #103 (High): The macOS builds are not notarized, so macOS blocks them
- #16 (Medium): The Windows program is not signed, so SmartScreen warns about it
- #342 (Medium - fixed in part, see #559): Installing a newer version gives no update prompt, and the install location is not remembered
- #428 (Medium - fixed, not yet verified): On macOS, double-clicking a .ablecraft or .als file does not open it

## 5. Audio thread: allocations, locks, thread starts and panics (5 Medium, 3 Low)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #593 (Medium): Every Set hand-over rebuilds the routing plan and Delay Compensation on the audio thread (#20's fix doesn't cover it)
- #594 (Medium): MIDI sent between tracks asks for memory on the audio thread every block (#571's fix doesn't cover it)
- #598 (Medium): A panic in the engine's own code in the output callback ends the whole program
- #592 (Low): Some delay lines are still made or grown on the audio thread when a latency changes (#572 and #586 again)
- #597 (Low): Resetting a Hi-Quality effect asks for memory on the audio thread
- #574 (Low - fixed, not yet verified): After a device panics on a worker thread, its track's controller list is lost and grown again on the audio thread
- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops

## 20. Playback, launching, the loop and Delay Compensation (5 Medium)

**Shared fix:** Engine fixes around clip launch, the loop wrap, reopening the output and chasing.

- #595 (Medium): Turning a send back up plays old audio into the return first
- #596 (Medium): An External Audio Effect or External Instrument in a rack chain does nothing, but Delay Compensation still counts its round trip
- #599 (Medium): A looping session clip rendered in a Set with a tempo lane comes out the wrong length (#208's fix doesn't reach it)
- #600 (Medium): A follow action can jump to a deactivated clip, which then plays silence
- #205 (Medium - fixed, not yet verified): Reopening the output at another sample rate drops MIDI out, chase and plug-in state

## 33. Plug-in hosting (3 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #602 (Medium): Rescanning plug-ins loads every VST3 in the standard folders, even when they are turned off or replaced
- #148 (Medium - fixed, not yet verified): Save as Default Set drops hosted plug-ins' settings
- #439 (Medium - fixed, not yet verified): The command-line modes can hang on exit after loading a hosted plug-in
- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0

## 39. Importing SFZ and Live Sets (2 Medium)

**Shared fix:** Read what the formats mean: controller-only SFZ regions, warp markers before the clip start.

- #605 (Medium): An SFZ region meant only for a controller (key -1 or an on_locc trigger) sounds on every key (#503's fix doesn't cover it)
- #608 (Medium): A warped clip that starts before its audio's first beat plays out of time up to its first kept warp marker

## 40. Desktop registration and single instance (1 Medium, 2 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #609 (Medium): The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written
- #606 (Low): On a file system without hard links, double-clicking a Set starts a second AbleCraft instead of handing it over
- #607 (Low): The Linux desktop entry breaks when AbleCraft's path holds %, $, a quote, a backtick or a backslash

## 41. Effects: settings and states (2 Medium, 1 Low)

**Shared fix:** Per-effect fixes: design filters at the running rate, pass the live sound where the mode says so, recover from a failed background build.

- #610 (Medium): At any rate but 48 kHz, the Drum Bus's Crunch and Boom filters sit at the wrong frequencies
- #612 (Medium): In Gate mode, Stutter's Repeat is silent for the first slice of every repeat
- #611 (Low): After one failed background build, the Convolution Reverb stops following Decay, Predelay and its cuts (#389's fix doesn't cover it)

## 42. Editing commands (3 Medium, 1 Low)

**Shared fix:** Per-command fixes in `editops`, `model` and `actions`: carry envelopes and warping through, warn when a rack's mix changes, follow the arm rules.

- #613 (Medium): Consolidating MIDI clips loses or changes their clip envelopes where no breakpoint falls in the part heard
- #614 (Medium): Slice to New MIDI Track 'At Hits' cuts warped audio clips away from their hits
- #615 (Medium): Ungrouping a rack puts its parallel chains in series without a word
- #616 (Low): The Arm shortcut can arm a group track, and doesn't disarm the others

## 43. Arrangement and Session clip editing (4 Medium, 3 Low)

**Shared fix:** Follow clips by id, act on the whole selection, respect frozen tracks and lane overlaps, and keep clip offsets in step.

- #617 (Medium): Resizing the right half of a split Arrangement MIDI clip makes it partly or wholly silent
- #618 (Medium): A new empty MIDI clip in the Arrangement lands on top of the clips already there
- #620 (Medium): A frozen track's clips can still be faded, deleted, split and duplicated
- #622 (Medium): Deleting several Ctrl+clicked Arrangement clips deletes only the focused one
- #619 (Low): Create Follow Action Chain loops back to the track's first clip, not the clip the chain started from
- #621 (Low): A fade or resize drag can jump to another clip partway through
- #623 (Low): Dragging a Session track's name sideways can drop it in the wrong place when columns differ in width

## 4. Tests that can pass without testing, or fail at random (5 Low)

**Shared fix:** Make each test able to fail: compare every channel, count NaN, fail on skipped devices, play what is generated.

- #628 (Low): A benchmark test changes the environment while other tests read it, which can crash the test run at random
- #629 (Low): The edit fuzz deletes scenes with its own copy of the steps, not the app's (#184 again)
- #85 (Low - fixed in part): The Network Sync test depends on timing
- #299 (Low - fixed, not yet verified): The stress report's "Wait now" column times a sync with nothing to do
- #452 (Low - fixed, not yet verified): The capacity test and benchmark start mid-song without chasing the notes already sounding

## 6. Interface details (1 Medium, 7 Low)

**Shared fix:** Small per-widget fixes.

- #626 (Medium): A drum kit's return-chain effects are toggled and removed by positions found in the old copy, which can crash (#530 again)
- #624 (Low): Drum pad and rack chain pan readouts show values 50 times too large
- #625 (Low): With file extensions hidden, tags added to a sample never show
- #627 (Low): Arrow keys in the User Library get stuck on empty-folder placeholder rows
- #603 (Low): Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open
- #531 (Low - fixed, not yet verified): Velocity Ramp uses the old values on the frame they are dragged or reset
- #175 (Low - fixed, not yet verified): Cycle Blend's view caches analyses by memory address
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note

## 9. Interface work done every frame (2 Medium, 2 Low)

**Shared fix:** Cache what is read from disk or the engine, recompute only on change, and draw only what is visible.

- #536 (Low - fixed, not yet verified): Settings re-applies the performance settings every frame it is shown
- #167 (Medium - fixed, not yet verified): Settings > Audio lists the system's inputs every frame
- #168 (Medium - fixed, not yet verified): The browser does work that grows with the square of the list, every frame
- #448 (Low - fixed, not yet verified): The MPE tab builds a curve for every note with expression each frame, visible or not

## 12. Command line and startup (1 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #506 (Low - fixed, not yet verified): A launch whose hand-over write fails takes the single-instance socket from the copy still running

## 13. Check and tool scripts (1 Medium, 1 Low)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #636 (Low): single-instance-check.py still ends with a traceback instead of FAIL when the hand-over fails (#568 again)
- #560 (Medium - fixed in part, see #590): mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again)

## 22. Network Sync (1 Medium, 1 Low)

**Shared fix:** Check and limit packets and peers, agree on tempo and signature, report a failed start.

- #601 (Medium): A copy that joins a session whose tempo never changed can still switch it to its own tempo (#480 again)
- #368 (Low - fixed, not yet verified): Network Sync shows as on with no error when its thread cannot start

## 32. Audio thread: too much work in one block (1 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample

## 37. MCP and scripting: permissions and paths (1 Medium, 1 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #604 (Medium): At the 'Play & navigate' level an assistant can still change saved settings through View > Console, header side and Follow (#494 again)
- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source

## 38. Comments, docs and process (1 Low, 1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #630 (Low): A manual table cell with bold or italic text can be measured one line short and overlap the next row
- #329 (Info): The fix commits reached `main` without a pull request

## 21. MCP: tool behaviour (2 Medium)

**Shared fix:** Per-tool fixes in `mcp.rs`/`mcp_live.rs`.

- #195 (Medium - fixed, not yet verified): In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch
- #364 (Medium - fixed, not yet verified): `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters

## 31. MIDI devices (1 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #491 (Low - fixed, not yet verified): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none

## 3. Bad values from files reaching the engine (1 Medium)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good

## 30. Browser (1 Low)

**Shared fix:** Refresh folder caches on change, open every folder level, move analysis off the UI thread.

- #76 (Low - fixed, not yet verified): Show Similar Files freezes the window while it analyses every sample

## Fixed, waiting to be verified

Every finding in these groups is fixed. Each needs a test that fails without its fix, or a
try-out in the app, before it moves to FIXED.md.

