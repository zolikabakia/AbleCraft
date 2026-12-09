# Fix groups

The open findings of [`ISSUES.md`](../ISSUES.md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-09 08:07 UTC: 24 groups with open work (94 open or partly fixed findings), and 4
groups whose findings are all fixed and wait to be verified. 154 grouped findings are fixed and not
yet verified; the fixes made before the groups existed are listed only in the Work list.

Groups with open work are listed by their highest open priority, then by how much is open.

## 1. CI workflows (1 High, 5 Medium, 13 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #565 (Low): Deleting a branch can cancel another branch's review run (#434's fix covers only tags)
- #564 (Low): Once the review report is cut, the full report gets a heading above every item
- #98 (High - fixed, not yet verified): A commit whose tests fail is still published as the Latest release
- #97 (Medium - fixed, not yet verified): Running Build by hand on any branch publishes that branch as the Latest release
- #99 (Medium - fixed, not yet verified): A branch name with a quote can overwrite or close another branch's fix list
- #101 (Medium - fixed, not yet verified): If clippy cannot run, the fix list says "0 findings"
- #309 (Medium - fixed, not yet verified): Third-party actions are pinned to movable tags
- #429 (Medium - fixed, not yet verified): Build scripts of vendored crates can read a token that can write issues
- #14 (Low - fixed, not yet verified): The review report points to a full list that does not exist
- #15 (Low - fixed, not yet verified): A failure before the build shows "No such file" instead of the real error
- #105 (Low - fixed, not yet verified): One Build run can cancel another branch's, and Build has no token limits
- #106 (Low - fixed, not yet verified): Two quick pushes to a new branch can make two fix-list issues
- #107 (Low - fixed, not yet verified): The release job and the packaging scripts read the version differently
- #108 (Low - fixed, not yet verified): A cut-off report keeps empty lint headings
- #109 (Low - fixed, not yet verified): The fix-list issue never says whether the tests passed
- #308 (Low - fixed, not yet verified): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low - fixed, not yet verified): A push to main can cancel main's own release halfway through its upload
- #431 (Low - fixed, not yet verified): Builds and the clippy report change with every new Rust release
- #434 (Low - fixed in part, see #565): Deleting a tag can cancel the review run of a branch with the same name

## 2. Release packaging (1 High, 10 Medium, 12 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

- #567 (Low): A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged'
- #566 (Low): The Linux install writes an icon cache that can hide icons other apps add later
- #563 (Low): The installers call a move between a release and its pre-release an update the wrong way round
- #562 (Low): Moving a Linux install with `--dir` leaves the old program behind when either version is unknown
- #561 (Medium): A release can go out without the Windows installer its notes promise
- #559 (Medium): Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it)
- #558 (Medium): The Windows installer won't build for a pre-release version
- #557 (Medium): The Linux menu entry doesn't start AbleCraft when the install folder's path has a space, and a pipe or ampersand in it can stop the install
- #103 (High): The macOS builds are not notarized, so macOS blocks them
- #16 (Medium): The Windows program is not signed, so SmartScreen warns about it
- #100 (Medium - fixed, not yet verified): The Linux release is packed by an unpinned, unchecked download
- #306 (Medium - fixed, not yet verified): The Linux AppImage needs glibc 2.38 or newer
- #342 (Medium - fixed in part, see #559): Installing a newer version gives no update prompt, and the install location is not remembered
- #427 (Medium - fixed, not yet verified): The Windows release may not start on a PC without the Visual C++ runtime
- #428 (Medium - fixed, not yet verified): On macOS, double-clicking a .ablecraft or .als file does not open it
- #96 (Low - fixed, not yet verified): A missing icon file builds the Windows exe without its icon, silently
- #112 (Low - fixed, not yet verified): The packaging and check scripts leave temporary folders behind
- #312 (Low - fixed, not yet verified): The AppImage script assumes x86_64
- #314 (Low - fixed, not yet verified): The advice for opening the unsigned macOS app no longer works
- #432 (Low - fixed, not yet verified): The macOS release fails at random when hdiutil reports "Resource busy"
- #433 (Low - fixed, not yet verified): On Linux, .ablecraft files are not associated with AbleCraft
- #435 (Low - fixed, not yet verified): A pre-release version gives the macOS app an invalid bundle version
- #451 (Low - fixed, not yet verified): Windows GNU builds get no icon, with no warning

## 4. Tests that can pass without testing (9 Medium, 22 Low)

**Shared fix:** Make each test able to fail: compare every channel, count NaN, fail on skipped devices, play what is generated.

- #554 (Low): `play_test_no_note_hangs` passes in its Latch and Echo cases even if no note ever sounds
- #553 (Low): The rule that puts the Graphics setting back to OpenGL has no test, though it has broken three times
- #551 (Low): The panic tests can fail at random on the shared panic counter
- #550 (Medium): The edit fuzz can't see a device that crashes during its renders
- #549 (Low): `--stress` exits 0 when the giant Set doesn't reopen whole (#186 again)
- #483 (Medium): The two new FFT misuse tests fail in CI, which tests the release build
- #83 (Medium - fixed, not yet verified): The "sounds the same with threads" tests can pass without testing anything
- #89 (Medium - fixed, not yet verified): The device golden test checks nothing for 19 of its runs
- #90 (Medium - fixed, not yet verified): The worst findings (#1, #17, #34, #55) have no test
- #180 (Medium - fixed, not yet verified): The sound comparisons in tests miss NaN
- #181 (Medium - fixed, not yet verified): 68 device golden runs are just the input passed through
- #182 (Medium - fixed, not yet verified): The device golden test skips devices missing from the recording
- #298 (Medium - fixed, not yet verified): The edit fuzz never plays most of the Sets it makes
- #84 (Low - fixed, not yet verified): `new_devices_are_made_outside_the_lock` fails at random
- #85 (Low - fixed, not yet verified): The Network Sync test depends on timing
- #91 (Low - fixed, not yet verified): Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data
- #93 (Low - fixed, not yet verified): The codec and export tests only check the left channel
- #94 (Low - fixed, not yet verified): A test opens the machine's real audio devices
- #177 (Low - fixed, not yet verified): A theme test races the other theme tests
- #184 (Low - fixed, not yet verified): The edit fuzz copies #56's bug and cannot see that kind of damage
- #189 (Low - fixed, not yet verified): The benchmark report says "best of three" but runs five
- #190 (Low - fixed, not yet verified): The codec tests leave their files in the temp folder
- #191 (Low - fixed, not yet verified): A test helper returns a constant that looks like a measurement
- #299 (Low - fixed, not yet verified): The stress report's "Wait now" column times a sync with nothing to do
- #302 (Low - fixed, not yet verified): The stacked stress Set is not mixed as its comment says
- #303 (Low - fixed, not yet verified): `--profile` lists the External Instrument stand-in as a real device
- #304 (Low - fixed, not yet verified): Re-recording the demo Set golden file fails without `tests/golden/`
- #398 (Low - fixed, not yet verified): The every-control test silently skips any device whose two renders differ
- #447 (Low - fixed, not yet verified): The command tests pass for ids that have no handler
- #452 (Low - fixed, not yet verified): The capacity test and benchmark start mid-song without chasing the notes already sounding
- #454 (Low - fixed, not yet verified): The giant-Set report says it reopened whole after comparing only the track count

## 5. Audio thread: allocations, locks and thread starts (12 Medium, 8 Low)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #488 (Low): `keep_pool` can start and then tear down a second worker pool for nothing
- #487 (Medium): Recording still asks for memory on the audio thread when the window draws slowly (#18 again)
- #484 (Medium): Recorded and monitored input can be seconds old after the engine stops reading for a while (#21's fix)
- #18 (Medium - fixed in part, see #487): Long recordings reallocate the take on the audio thread
- #20 (Medium - fixed, not yet verified): Many more allocations on the audio thread every block
- #21 (Medium - fixed, not yet verified): The output waits on a lock shared with the input callback
- #30 (Medium - fixed, not yet verified): Sending MIDI out can stall the audio thread, and its queue has no limit
- #45 (Medium - fixed, not yet verified): Grain Studio allocates hundreds of strings on the audio thread every block
- #49 (Medium - fixed, not yet verified): Loading a sample into Cycle Blend stalls the audio
- #60 (Medium - fixed, not yet verified): The tempo follower does heavy work on the audio thread once a second
- #207 (Medium - fixed, not yet verified): Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock
- #391 (Medium - fixed, not yet verified): A drum kit with many macro mappings does quadratic work on every engine sync
- #394 (Medium - fixed, not yet verified): The granular instruments look up controls by name inside per-sample and per-grain loops
- #19 (Low - fixed, not yet verified): The worker threads are started on the audio thread
- #23 (Low - fixed, not yet verified): Launching a scene with a tempo clones the whole Set under the lock
- #24 (Low - fixed, not yet verified): A Hi-Quality effect on a wider bus allocates on the audio thread
- #25 (Low - fixed, not yet verified): The FFT quietly takes a lock, or skips the transform, on bad input
- #140 (Low - fixed, not yet verified): Grain Stream and Studio can allocate on the audio thread while a key is held
- #294 (Low - fixed, not yet verified): The test tone's audio is freed on the audio thread
- #389 (Low - fixed, not yet verified): If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread

## 6. Interface details (1 High, 4 Medium, 26 Low)

**Shared fix:** Small per-widget fixes.

- #548 (Low): With the computer MIDI keyboard on a non-QWERTY layout, some key mappings never fire and some note keys stop playing
- #547 (Low): After Narrow or Widen Grid, the status line names the wrong grid
- #543 (Medium): Takes recorded at once on two tracks whose names clean up alike are written to one file, one over the other
- #542 (Low): After inserting, duplicating or deleting a scene, the scenes below show a stray number beside their row number
- #535 (Low): A saved thread count above this computer's cores shows no choice in Settings but stays in use
- #533 (Low): After slicing or deleting a zone, the zone count under the editor is out of date for a frame
- #532 (Low): The Generate picker marks no entry when a clip stores an index past the end
- #531 (Low): Velocity Ramp uses the old values on the frame they are dragged or reset
- #529 (High): Drawing the waveform of audio with no frames crashes AbleCraft
- #528 (Low): The Tuner names octaves one higher than the rest of AbleCraft
- #527 (Low): A zone's Start and End fields can cross, leaving a zone that plays one frame
- #526 (Medium): Dragging a Multi Sampler zone's End to 0 s makes it play the whole sample
- #522 (Low): Separate Stems on a deactivated clip makes silent, deactivated stems
- #509 (Low): A second, different file dialog asked for in the same frame is silently dropped
- #161 (Medium - fixed in part, see #540): Moving an arrangement clip sweeps up automation it passes over
- #197 (Low - fixed, not yet verified): The MPE tab freezes the window on a Set with a time signature of 0
- #420 (Low - fixed, not yet verified): Options > Edit Key Map opens Settings every time, even when turning Key Map off
- #423 (Low - fixed, not yet verified): Dragging a rack from the browser into a chain nests a rack inside a rack
- #415 (Medium - fixed, not yet verified): View > Zoom In makes the interface smaller on a display scaled above 100 %
- #80 (Low - fixed, not yet verified): A very short fader jumps to +6 dB when pressed
- #165 (Low - fixed, not yet verified): Automation points snap to the grid with Snap off
- #175 (Low - fixed, not yet verified): Cycle Blend's view caches analyses by memory address
- #176 (Low - fixed, not yet verified): Loading Cycle Blend's source B also fills an empty A
- #295 (Low - fixed, not yet verified): Dragging the time signature denominator from 32 or 64 jumps elsewhere
- #410 (Low - fixed, not yet verified): A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note
- #414 (Low - fixed, not yet verified): With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo
- #421 (Low - fixed, not yet verified): The Clip panel's Start, End, Position and Length can show an impossible sixteenth
- #424 (Low - fixed, not yet verified): An effect added to an empty drum pad names its chain after the wrong note
- #425 (Low - fixed, not yet verified): The drum pad panel's Volume knob jumps a quiet pad up and can store a macro's value
- #426 (Low - fixed, not yet verified): The metronome popup's Volume goes to 200 %, Settings' slider only to 150 %
- #443 (Low - fixed, not yet verified): A quick drag on an MPE point can add a new point instead of moving it

## 8. Clip positions, loops, offsets and warp (9 Medium, 4 Low)

**Shared fix:** Shared helpers for a clip's played region (offset, loop, start marker, warp) used by recording, export, consolidate, convert and slice.

- #544 (Medium): Notes recorded into a playing session clip land in the wrong place when its start marker or loop start isn't 0
- #538 (Medium): Recording, Duplicate, Copy to Arrangement and copy-drags can leave two clips playing over each other on one lane (#405 again)
- #524 (Low): Slice to New MIDI Track doesn't keep the source clip's loop
- #523 (Low): Slice to New MIDI Track's '1 Bar' uses the Set's base time signature
- #521 (Low): Audio Quantize turns warping on and sets the clip's tempo even when it pins no hits
- #519 (Medium): Consolidating MIDI puts clip envelope points where the clip was never heard (#154 again)
- #518 (Medium): Consolidate gives out-of-time audio in a Set with a tempo lane (#153's fix doesn't reach it)
- #171 (Medium - fixed, not yet verified): Stretch ×2 or /2 leaves the loop and markers behind
- #118 (Medium - fixed, not yet verified): Convert to MIDI puts notes at the wrong times on looped or warped clips
- #153 (Medium - fixed in part, see #518): Consolidated audio drifts out of time when the tempo changes
- #208 (Medium - fixed, not yet verified): Export, freeze and bounce are cut short or padded when the Set has a tempo lane
- #266 (Medium - fixed, not yet verified): Audio Quantize throws away hand-placed warp markers
- #272 (Low - fixed, not yet verified): Slice to New MIDI Track slices audio the clip never plays

## 9. Interface work done every frame (3 Medium, 9 Low)

**Shared fix:** Cache what is read from disk or the engine, recompute only on change, and draw only what is visible.

- #537 (Low): The craft theme's JSON is rebuilt before every frame
- #536 (Low): Settings re-applies the performance settings every frame it is shown
- #66 (Medium - fixed, not yet verified): The note editor copies the whole Set every frame when folded to the scale
- #167 (Medium - fixed, not yet verified): Settings > Audio lists the system's inputs every frame
- #168 (Medium - fixed, not yet verified): The browser does work that grows with the square of the list, every frame
- #77 (Low - fixed, not yet verified): The Groove chooser reads every groove file every frame while open
- #82 (Low - fixed, not yet verified): The interface takes the engine lock every frame to read the sample rate
- #178 (Low - fixed, not yet verified): The status bar's clip overview copies the whole clip every frame
- #198 (Low - fixed, not yet verified): The Plug-Ins browser reads and parses the plug-in list from disk every frame
- #289 (Low - fixed, not yet verified): Settings > Plug-Ins reads the plug-in list from disk every frame
- #290 (Low - fixed, not yet verified): With Settings open, the interface takes the engine lock several times a frame
- #448 (Low - fixed, not yet verified): The MPE tab builds a curve for every note with expression each frame, visible or not

## 12. Command line and startup (1 Medium, 7 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #556 (Low): The error for two modes at once names only 7 of the 12 modes
- #555 (Low): Command-line options that don't apply to the chosen mode are ignored without a word
- #552 (Low): `--mcp` exits 0 when the MCP server stops on an error
- #506 (Low): A launch whose hand-over write fails takes the single-instance socket from the copy still running
- #505 (Medium): Sets handed to the running AbleCraft can be lost while the new launch says they were handed over (#458 again)
- #502 (Low): An empty or damaged `instance.key` breaks single-instance for good
- #229 (Low - fixed, not yet verified): Any window error switches the Graphics setting back to OpenGL
- #482 (Low - fixed, not yet verified): With an unknown ABLECRAFT_GRAPHICS value, a DirectX start that fails no longer puts the setting back

## 13. Check and tool scripts (1 Medium, 6 Low)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #568 (Low): single-instance-check.py can end with a traceback instead of FAIL
- #560 (Medium): mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again)
- #111 (Low - fixed, not yet verified): `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire
- #310 (Low - fixed, not yet verified): capture-popups' startup wait can crash or not wait at all
- #313 (Low - fixed, not yet verified): linux-feature-check finds nothing when run outside the repository root
- #315 (Low - fixed, not yet verified): capture-popups passes any extra word in a wheel step as a key flag
- #436 (Low - fixed, not yet verified): remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root

## 11. Ids and indices left stale after inserts, deletes and moves (2 Medium, 6 Low)

**Shared fix:** Refer to tracks, chains, devices and clips by id instead of by position.

- #546 (Low): Deleting an arrangement clip leaves the multi-clip selection naming other clips
- #545 (Low): Insert Track with a group selected puts the new track between the group's header and its members
- #540 (Medium): A clip dragged onto another track and then sideways moves the wrong automation (#161's fix doesn't cover it)
- #539 (Low): After New or Open, tracks can show the old Set's lane heights and automation lanes
- #530 (Low): Removing a drum pad's effect indexes the edited kit with positions found in the old one
- #499 (Low): An MPE point drag can move a point on another note when the picked note changes mid-drag
- #170 (Medium - fixed, not yet verified): Rack macro mappings move to the wrong chain or device
- #406 (Low - fixed, not yet verified): A clip drag moves whichever clip now sits at the dragged clip's old index

## 14. Multi Sampler, SoundFont and SFZ playback (1 Medium, 5 Low)

**Shared fix:** Rework the Multi Sampler's loop, release and event order, and read the SFZ/SF2 settings it already supports.

- #510 (Low): A Multi Sampler voice can keep playing a replaced sample at the old position and pitch
- #508 (Low): Two SoundFonts of one name can share a sample folder when their 32-bit hashes collide
- #503 (Medium): SFZ release-trigger regions, round-robins and random layers all play at once on every note
- #121 (Low - fixed, not yet verified): A SoundFont sample below 8 kHz plays too high and too fast
- #479 (Low - fixed, not yet verified): Every sample file below 8 kHz is still read as 8 kHz, so it plays too high and too fast (#121 again)
- #231 (Low - fixed, not yet verified): The SFZ cap of 1,024 settings per header lets about 2,047 through

## 19. Hanging notes (3 Medium, 3 Low)

**Shared fix:** Track sounding notes per output and send note-offs whenever a route, chain, effect or the engine changes or stops.

- #514 (Low): Cycle Blend and the granular instruments start notes queued before a Stop, which then hang
- #513 (Low): The six drum synths ignore All Sound Off and All Notes Off (#396 again)
- #512 (Medium): Duo Synth: with the pedal down, a key struck again is cut off at pedal-up (#131 again)
- #492 (Medium): All Notes Off from a keyboard leaves channel 1's notes and earlier notes on a channel held, and cuts other channels' notes
- #438 (Medium - fixed, not yet verified): Quitting or turning the audio engine off leaves notes sounding on an external synth
- #174 (Low - fixed, not yet verified): The Drum Synth's pads can leave a note held

## 22. Network Sync (2 Medium, 1 Low, 1 Info)

**Shared fix:** Check and limit packets and peers, agree on tempo and signature, report a failed start.

- #8 (Info - fixed, not yet verified): Anyone on the network can change tempo and start/stop
- #29 (Medium - fixed, not yet verified): A stream of UDP packets stops Network Sync from sending
- #192 (Medium - fixed, not yet verified): A copy joining Network Sync can switch the session to its own tempo
- #368 (Low - fixed, not yet verified): Network Sync shows as on with no error when its thread cannot start

## 32. Audio thread: too much work in one block (1 Medium, 2 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #390 (Medium - fixed, not yet verified): The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates
- #253 (Low - fixed, not yet verified): The spectral effects move their whole input window every sample
- #397 (Low - fixed, not yet verified): A burst of notes on a Plucked Duo Synth can overload one audio block

## 20. Playback, launching and the loop (2 Medium, 1 Low)

**Shared fix:** Engine fixes around clip launch, the loop wrap, reopening the output and chasing.

- #525 (Low): The Tempo Follower can jump on one fresh estimate after a silence
- #205 (Medium - fixed, not yet verified): Reopening the output at another sample rate drops MIDI out, chase and plug-in state
- #283 (Medium - fixed, not yet verified): Clicking the beat ruler while playing skips note chasing

## 25. Return tracks and sends (2 Medium)

**Shared fix:** One `remove_return` that moves sends, lanes and clip envelopes, and engine support for devices on returns and Main.

- #485 (Medium): An External Audio Effect on a return track or Main passes its sound through dry
- #486 (Medium): A modulator on Main aimed at Main's own volume or pan does nothing

## 37. MCP and scripting: permissions and paths (2 Medium, 3 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #498 (Low): The MCP server refuses a valid token when the client writes 'bearer' in another case
- #494 (Medium): At the 'Play & navigate' level an assistant can change the person's saved settings through View zoom
- #493 (Medium): At the 'Play & navigate' level an assistant can edit the Set through `view.take_lanes`
- #126 (Low - fixed, not yet verified): On Windows, another user can take over AbleCraft's hand-over pipe
- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source

## 38. Comments and process (13 Low, 1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #490 (Low): `Fft::process`'s doc says a short buffer is left as it is, but it is now zeroed
- #489 (Low): `keep_take_room` carries `keep_pool`'s doc comment
- #329 (Info): The fix commits reached `main` without a pull request
- #481 (Low - fixed, not yet verified): `stems::separate`'s doc comment sits on `MAX_SECS`
- #145 (Low - fixed, not yet verified): The `TUNE` table is written but never read
- #155 (Low - fixed, not yet verified): The Showcase's Info text gets the Fill's follow action backwards
- #243 (Low - fixed, not yet verified): A settings doc comment sits on the wrong field
- #339 (Low - fixed, not yet verified): `remap_track`'s doc comment starts with another function's text
- #351 (Low - fixed, not yet verified): `run_effect`'s doc comment sits on `fault`
- #359 (Low - fixed, not yet verified): `run_devices`' doc comment starts with a stray line about rack chains
- #399 (Low - fixed, not yet verified): Four doc comments sit on the wrong item
- #449 (Low - fixed, not yet verified): Three doc comments about the command catalog are out of date
- #450 (Low - fixed, not yet verified): The plug-in shutdown comment in `main.rs` sits above the graphics fallback
- #467 (Low - fixed, not yet verified): Four more doc comments sit on the wrong item

## 21. MCP: tool behaviour (3 Medium, 4 Low)

**Shared fix:** Per-tool fixes in `mcp.rs`/`mcp_live.rs`.

- #500 (Low): Requests queued when the MCP server restarts get a 504 timeout instead of a clear refusal
- #497 (Low): `wait_for_change` ends on an assistant's own edits, not only the person's
- #496 (Low): `run_command` reports success for commands that did nothing
- #195 (Medium - fixed, not yet verified): In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch
- #196 (Medium - fixed, not yet verified): An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state
- #364 (Medium - fixed, not yet verified): `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters
- #446 (Low - fixed, not yet verified): `app.command` answers 'unknown command' for commands that exist but can't run here

## 24. Frozen tracks and Unfreeze (2 Medium)

**Shared fix:** Make Unfreeze restore only what Freeze replaced, give each render a unique file, and refuse edits to a frozen track's devices and clips.

- #520 (Medium): Insert, Delete, Cut, Paste and Duplicate Time on a frozen track are undone by Unfreeze
- #162 (Medium - fixed, not yet verified): A clip dropped or pasted onto a group or frozen track disappears

## 26. Undo steps that flood the history or are empty (1 Medium)

**Shared fix:** Add undo steps only for real edits by the person, and only when something changed.

- #281 (Medium - fixed, not yet verified): MIDI clock, mapped knobs and control surfaces flood the undo history

## 31. MIDI devices (1 Medium, 3 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #491 (Low): A MIDI output plugged in or out while the outputs open can be opened twice or skipped
- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none

## 10. No size or count limits on files and input (3 Medium, 1 Low)

**Shared fix:** A shared size-checked read for every file type, and caps on notes, devices, clip lengths and generated output.

- #507 (Medium): Opening a huge `.sfz` reads the whole file into memory, twice, with no size limit
- #501 (Medium): Separate Stems can still run out of memory on a recording that passes the 10-minute check (#43 again)
- #495 (Medium): `set_clip_notes` takes any clip length and any note start or length
- #408 (Low - fixed, not yet verified): Opening a huge `.ablecraft` file can use up all memory

## 3. Bad values from files reaching the engine (2 Medium)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #504 (Medium): Convert Melody to MIDI hangs and fills memory on audio below 100 Hz sample rate
- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good

## 7. Effect and instrument sound bugs (1 Medium, 3 Low)

**Shared fix:** Per-device fixes, each checked with the golden and every-control tests.

- #511 (Medium): Grain Studio plays out of tune in a non-equal tuning, by several semitones with Glide up (#138 again)
- #515 (Low): A stolen granular voice's grains keep playing at the old pitch with the new note's envelope
- #516 (Low): Stutter Repeat with Grid 1 Bar cuts its slice short below about 28 BPM
- #517 (Low): The Saturating Limiter reports less latency than it adds when 3 ms isn't a whole number of samples

## 30. Browser (2 Low)

**Shared fix:** Refresh folder caches on change, open every folder level, move analysis off the UI thread.

- #534 (Low): The browser's Back and Forward keep Show Similar Files and the old folder lists
- #76 (Low - fixed, not yet verified): Show Similar Files freezes the window while it analyses every sample

## 15. Devices placed where the interface would refuse them (3 Medium)

**Shared fix:** One `place_device` rule (one instrument per MIDI track, MIDI effects only on MIDI tracks, no rack in a rack) used by MCP, paste, hot-swap, convert, slice, extract and ungroup.

- #541 (Medium): A device's Move Left and Move Right can put an effect before the instrument, and add empty undo steps
- #236 (Medium - fixed, not yet verified): Convert to New MIDI Track can put two instruments on one track
- #265 (Medium - fixed, not yet verified): Slice to New MIDI Track can make a track with two instruments

## Fixed, waiting to be verified

Every finding in these groups is fixed. Each needs a test that fails without its fix, or a
try-out in the app, before it moves to FIXED.md.

### 33. Plug-in hosting (3 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #148 (Medium - fixed, not yet verified): Save as Default Set drops hosted plug-ins' settings
- #363 (Medium - fixed, not yet verified): The first plug-in folder change of a session rescans the old folders
- #439 (Medium - fixed, not yet verified): The command-line modes can hang on exit after loading a hosted plug-in
- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0
