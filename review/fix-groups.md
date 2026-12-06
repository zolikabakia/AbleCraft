# Fix groups

The open findings of [`REVIEW.md`](../REVIEW.md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-06 01:08 UTC: 30 groups with open work (262 open or partly fixed findings), and 8
groups whose findings are all fixed and wait to be verified. 69 grouped findings are fixed and not
yet verified; the fixes made before the groups existed are listed only in the Work list.

Groups with open work are listed by their highest open priority, then by how much is open.

## 1. CI workflows (1 High, 5 Medium, 11 Low)

**Shared fix:** Tidy `build.yml`/`review.yml`: permissions, concurrency, pinned versions, honest reports.

- #98 (High): A commit whose tests fail is still published as the Latest release
- #97 (Medium): Running Build by hand on any branch publishes that branch as the Latest release
- #99 (Medium): A branch name with a quote can overwrite or close another branch's fix list
- #101 (Medium): If clippy cannot run, the fix list says "0 findings"
- #309 (Medium): Third-party actions are pinned to movable tags
- #429 (Medium): Build scripts of vendored crates can read a token that can write issues
- #14 (Low): The review report points to a full list that does not exist
- #15 (Low): A failure before the build shows "No such file" instead of the real error
- #105 (Low): One Build run can cancel another branch's, and Build has no token limits
- #106 (Low): Two quick pushes to a new branch can make two fix-list issues
- #107 (Low): The release job and the packaging scripts read the version differently
- #108 (Low): A cut-off report keeps empty lint headings
- #109 (Low): The fix-list issue never says whether the tests passed
- #308 (Low): The review workflow can miss its fix-list issue and open a duplicate
- #430 (Low): A push to main can cancel main's own release halfway through its upload
- #431 (Low): Builds and the clippy report change with every new Rust release
- #434 (Low): Deleting a tag can cancel the review run of a branch with the same name

## 2. Release packaging (1 High, 6 Medium, 8 Low)

**Shared fix:** Signing, notarization, runtime and file associations per platform.

- #103 (High): The macOS builds are not notarized, so macOS blocks them
- #16 (Medium): The Windows program is not signed, so SmartScreen warns about it
- #100 (Medium): The Linux release is packed by an unpinned, unchecked download
- #306 (Medium): The Linux AppImage needs glibc 2.38 or newer
- #342 (Medium): Installing a newer version gives no update prompt, and the install location is not remembered
- #427 (Medium): The Windows release may not start on a PC without the Visual C++ runtime
- #428 (Medium): On macOS, double-clicking a .ablecraft or .als file does not open it
- #96 (Low): A missing icon file builds the Windows exe without its icon, silently
- #112 (Low): The packaging and check scripts leave temporary folders behind
- #312 (Low): The AppImage script assumes x86_64
- #314 (Low): The advice for opening the unsigned macOS app no longer works
- #432 (Low): The macOS release fails at random when hdiutil reports "Resource busy"
- #433 (Low): On Linux, .ablecraft files are not associated with AbleCraft
- #435 (Low): A pre-release version gives the macOS app an invalid bundle version
- #451 (Low): Windows GNU builds get no icon, with no warning

## 4. Tests that can pass without testing (7 Medium, 22 Low)

**Shared fix:** Make each test able to fail: compare every channel, count NaN, fail on skipped devices, play what is generated.

- #83 (Medium): The "sounds the same with threads" tests can pass without testing anything
- #89 (Medium): The device golden test checks nothing for 19 of its runs
- #90 (Medium): The worst findings (#1, #17, #34, #55) have no test
- #180 (Medium): The sound comparisons in tests miss NaN
- #181 (Medium): 68 device golden runs are just the input passed through
- #182 (Medium): The device golden test skips devices missing from the recording
- #298 (Medium): The edit fuzz never plays most of the Sets it makes
- #84 (Low): `new_devices_are_made_outside_the_lock` fails at random
- #85 (Low): The Network Sync test depends on timing
- #91 (Low): Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data
- #93 (Low): The codec and export tests only check the left channel
- #94 (Low): A test opens the machine's real audio devices
- #95 (Low): The benchmark sends note-offs on the wrong channel
- #177 (Low): A theme test races the other theme tests
- #184 (Low): The edit fuzz copies #56's bug and cannot see that kind of damage
- #189 (Low): The benchmark report says "best of three" but runs five
- #190 (Low): The codec tests leave their files in the temp folder
- #191 (Low): A test helper returns a constant that looks like a measurement
- #299 (Low): The stress report's "Wait now" column times a sync with nothing to do
- #302 (Low): The stacked stress Set is not mixed as its comment says
- #303 (Low): `--profile` lists the External Instrument stand-in as a real device
- #304 (Low): Re-recording the demo Set golden file fails without `tests/golden/`
- #398 (Low): The every-control test silently skips any device whose two renders differ
- #447 (Low): The command tests pass for ids that have no handler
- #452 (Low): The capacity test and benchmark start mid-song without chasing the notes already sounding
- #453 (Low): The edit fuzz's check passes notes with zero or negative lengths and clips with a NaN offset
- #454 (Low): The giant-Set report says it reopened whole after comparing only the track count
- #455 (Low): The benchmark reports a device it could not create as costing nothing
- #456 (Low): The golden comparison measures every difference against the loudest value of both channels

## 5. Audio thread: allocations, locks and thread starts (14 Medium, 9 Low)

**Shared fix:** Give each device and the engine its buffers in `prepare`, use fixed-size lock-free queues, move frees and thread starts off the audio thread.

- #18 (Medium): Long recordings reallocate the take on the audio thread
- #20 (Medium): Many more allocations on the audio thread every block
- #21 (Medium): The output waits on a lock shared with the input callback
- #30 (Medium): Sending MIDI out can stall the audio thread, and its queue has no limit
- #45 (Medium): Grain Studio allocates hundreds of strings on the audio thread every block
- #48 (Medium): Resonators, Three-Band Dynamics and the Vocoder allocate on the audio thread
- #49 (Medium): Loading a sample into Cycle Blend stalls the audio
- #60 (Medium): The tempo follower does heavy work on the audio thread once a second
- #207 (Medium): Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock
- #235 (Medium): The Multi Sampler and One-Shot Sampler allocate on the audio thread
- #245 (Medium): Pitch Correct allocates on the audio thread about 47 times a second
- #391 (Medium): A drum kit with many macro mappings does quadratic work on every engine sync
- #394 (Medium): The granular instruments look up controls by name inside per-sample and per-grain loops
- #462 (Medium): MIDI Echo allocates on the audio thread as it remembers its echoes
- #19 (Low): The worker threads are started on the audio thread
- #23 (Low): Launching a scene with a tempo clones the whole Set under the lock
- #24 (Low): A Hi-Quality effect on a wider bus allocates on the audio thread
- #25 (Low): The FFT quietly takes a lock, or skips the transform, on bad input
- #51 (Low): Automating a drum kit macro allocates a string per mapping
- #140 (Low): Grain Stream and Studio can allocate on the audio thread while a key is held
- #294 (Low): The test tone's audio is freed on the audio thread
- #389 (Low): If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread
- #392 (Low): The Auto Filter allocates on the audio thread the first time it gets a sidechain key

## 6. Interface details (3 Medium, 18 Low)

**Shared fix:** Small per-widget fixes.

- #161 (Medium): Moving an arrangement clip sweeps up automation it passes over
- #402 (Medium): Cut on a Shift-selected block of clip slots copies one clip but deletes them all
- #415 (Medium): View > Zoom In makes the interface smaller on a display scaled above 100 %
- #80 (Low): A very short fader jumps to +6 dB when pressed
- #165 (Low): Automation points snap to the grid with Snap off
- #175 (Low): Cycle Blend's view caches analyses by memory address
- #176 (Low): Loading Cycle Blend's source B also fills an empty A
- #254 (Low): Stacks' Chord Every shows a quarter of the real value
- #255 (Low): Euclidean's status line reports Hits as set, not as used
- #256 (Low): Chop's status line counts the notes it skipped
- #286 (Low): Narrow Grid from a 1-bar grid always jumps to 2 beats
- #295 (Low): Dragging the time signature denominator from 32 or 64 jumps elsewhere
- #407 (Low): Dragging a playing session clip to the empty area makes a new track and stops the clip
- #410 (Low): A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note
- #412 (Low): Copied notes can be pasted into an audio clip, where they stay hidden but are saved
- #414 (Low): With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo
- #421 (Low): The Clip panel's Start, End, Position and Length can show an impossible sixteenth
- #424 (Low): An effect added to an empty drum pad names its chain after the wrong note
- #425 (Low): The drum pad panel's Volume knob jumps a quiet pad up and can store a macro's value
- #426 (Low): The metronome popup's Volume goes to 200 %, Settings' slider only to 150 %
- #443 (Low): A quick drag on an MPE point can add a new point instead of moving it

## 7. Effect and instrument sound bugs (13 Medium, 6 Low)

**Shared fix:** Per-device fixes, each checked with the golden and every-control tests.

- #46 (Medium): Pitch Correct does nothing at 96 kHz and above
- #52 (Medium): A synced Tempo Echo longer than 4.5 s is cut short, and Wobble reads past it
- #127 (Medium): Pitch Correct's dry and wet sound arrive 15 ms apart
- #128 (Medium): The Saturating Limiter's lookahead doesn't stop peaks
- #129 (Medium): Multi Drive's Rectify shape outputs DC on silence
- #130 (Medium): The granular Random LFO ignores its rate
- #133 (Medium): Long synced times in Granular Delay and Triple Filter Delay are cut short
- #135 (Medium): The Snare Synth's second partial clicks every cycle
- #136 (Medium): After one correction, Pitch Correct comb-filters the sound
- #203 (Medium): A delay or reverb can switch itself off before its echo comes out
- #246 (Medium): Spectral Delay, Blur and Resonator mix the dry sound one sample early
- #247 (Medium): Looper Overdub at Half or Double speed damages the loop
- #393 (Medium): In Grain Stream, LFO Key does nothing unless LFO Restart is on
- #137 (Low): Vinyl, Tube Drive and Pedal add a DC offset
- #139 (Low): Spectral Delay's longest time shrinks at high sample rates
- #143 (Low): Cycle Blend's Blend mode is silent with only sample B
- #144 (Low): Dual Reverb's last reflections clamp at maximum Predelay and Size
- #252 (Low): Granular Delay reads past its 4-second buffer at high pitch and low Frequency
- #257 (Low): In benchmark mode the Frequency Shifter shifts by twice the amount

## 8. Clip positions, loops, offsets and warp (9 Medium, 7 Low)

**Shared fix:** Shared helpers for a clip's played region (offset, loop, start marker, warp) used by recording, export, consolidate, convert and slice.

- #59 (Medium): Changing a warped clip's BPM leaves its warp markers behind
- #118 (Medium): Convert to MIDI puts notes at the wrong times on looped or warped clips
- #153 (Medium): Consolidated audio drifts out of time when the tempo changes
- #171 (Medium): Stretch ×2 or /2 leaves the loop and markers behind
- #208 (Medium): Export, freeze and bounce are cut short or padded when the Set has a tempo lane
- #266 (Medium): Audio Quantize throws away hand-placed warp markers
- #292 (Medium): Arpeggiate throws away probability, velocity range and MPE
- #382 (Medium): Consolidate brings back the notes of deactivated clips
- #403 (Medium): Notes recorded into the right half of a split arrangement clip land in a part that never plays
- #62 (Low): Consolidate keeps notes that are never heard
- #154 (Low): Consolidating MIDI clips drops their groove and envelopes
- #272 (Low): Slice to New MIDI Track slices audio the clip never plays
- #273 (Low): Changing a warped clip's BPM leaves its clip envelopes behind
- #379 (Low): Export MIDI Clip ignores the clip's start marker and loop
- #405 (Low): Dragging an arrangement clip can leave two clips playing over each other on one lane
- #217 (Low - fixed, not yet verified): Exporting the loop range leaves out notes that began before the loop

## 9. Interface work done every frame (4 Medium, 10 Low)

**Shared fix:** Cache what is read from disk or the engine, recompute only on change, and draw only what is visible.

- #66 (Medium): The note editor copies the whole Set every frame when folded to the scale
- #75 (Medium): The browser reads folders from disk every frame in Current Project and User Library
- #167 (Medium): Settings > Audio lists the system's inputs every frame
- #168 (Medium): The browser does work that grows with the square of the list, every frame
- #77 (Low): The Groove chooser reads every groove file every frame while open
- #78 (Low): The Date Modified column asks the disk for every file's date every frame
- #82 (Low): The interface takes the engine lock every frame to read the sample rate
- #178 (Low): The status bar's clip overview copies the whole clip every frame
- #198 (Low): The Plug-Ins browser reads and parses the plug-in list from disk every frame
- #202 (Low): While an assistant waits for a change, the interface takes the engine lock ten times a second
- #289 (Low): Settings > Plug-Ins reads the plug-in list from disk every frame
- #290 (Low): With Settings open, the interface takes the engine lock several times a frame
- #385 (Low): The selection check hashes every note of the selected clip each frame
- #448 (Low): The MPE tab builds a curve for every note with expression each frame, visible or not

## 10. No size or count limits on files and input (5 Medium, 7 Low)

**Shared fix:** A shared size-checked read for every file type, and caps on notes, devices, clip lengths and generated output.

- #134 (Medium): The Generate tools freeze or run out of memory on a very long clip
- #169 (Medium): Arpeggiate on a very long note hangs or runs out of memory
- #291 (Medium): Arpeggiate on a clip with many notes freezes the window
- #361 (Medium): Nothing limits how many devices or notes an assistant adds in one call
- #378 (Medium): Presets, kits, grooves and tunings that are not gzip-compressed are read with no size limit
- #42 (Low): A hostile SoundFont can fill the disk
- #43 (Low): Separate Stems on a long file can run out of memory
- #120 (Low): Convert to MIDI freezes the window on a long clip
- #230 (Low): A Set past 512 MB unpacked can report bad text instead of "too big"
- #231 (Low): The SFZ cap of 1,024 settings per header lets about 2,047 through
- #250 (Low): The Connect transform can freeze the window on two notes far apart
- #408 (Low): Opening a huge `.ablecraft` file can use up all memory

## 12. Command line and startup (2 Medium, 8 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #88 (Medium): `--export` can export the demo song instead and still report success
- #300 (Medium): `--export` writes only the loop when the Set was saved with the loop on
- #87 (Low): A second launch drops `--control` and `--arrangement`
- #92 (Low): Command-line typos are read as Set names
- #185 (Low): Command-line options take the next option as their value
- #186 (Low): `--stress` and `--profile` hide write errors and problems
- #187 (Low): With several Sets on the command line, only the last opens
- #188 (Low): An unknown ABLECRAFT_GRAPHICS value quietly means OpenGL
- #229 (Low): Any window error switches the Graphics setting back to OpenGL
- #301 (Low): `--export` writes WAV data under any unknown extension

## 13. Check and tool scripts (1 Medium, 9 Low)

**Shared fix:** Make the scripts fail clearly and run from anywhere.

- #102 (Medium): The check scripts cannot fail
- #104 (Low): `single-instance-check.py` crashes with NameError when AbleCraft doesn't start
- #110 (Low): `mcp-batch-undo-check.py` crashes on an error answer
- #111 (Low): `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire
- #307 (Low): On Windows the single-instance check hands over to the person's own AbleCraft
- #310 (Low): capture-popups' startup wait can crash or not wait at all
- #311 (Low): mcp-check crashes with a traceback instead of saying what failed
- #313 (Low): linux-feature-check finds nothing when run outside the repository root
- #315 (Low): capture-popups passes any extra word in a wheel step as a key flag
- #436 (Low): remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root

## 11. Ids and indices left stale after inserts, deletes and moves (2 Medium, 7 Low)

**Shared fix:** Refer to tracks, chains, devices and clips by id instead of by position.

- #147 (Medium): Inserting a track can move another track's routing onto the new track
- #170 (Medium): Rack macro mappings move to the wrong chain or device
- #72 (Low): Deleting a device leaves its automation lanes and modulator targets behind
- #81 (Low): The Rename dialog can rename the wrong clip or track if the Set changes
- #285 (Low): Tracks made from a saved default track keep the original's modulator targets
- #287 (Low): The selected locator index goes stale when locators are added or removed
- #296 (Low): Deleting a chain above the selected one selects a different chain
- #384 (Low): Automation on a device in a drum kit's return chain has no name, start value or effect
- #406 (Low): A clip drag moves whichever clip now sits at the dragged clip's old index

## 14. Multi Sampler, SoundFont and SFZ playback (5 Medium, 4 Low)

**Shared fix:** Rework the Multi Sampler's loop, release and event order, and read the SFZ/SF2 settings it already supports.

- #233 (Medium): Multi Sampler: with the pedal down, a key struck again is cut off at pedal-up
- #234 (Medium): Any zone change stops every note the Multi Sampler is playing, with a click
- #370 (Medium): A looped Multi Sampler or SoundFont note stops dead at the loop end on key-up instead of releasing
- #374 (Medium): A `//` comment containing `/*` swallows the rest of an SFZ file
- #375 (Medium): SFZ loop points and sample offsets are ignored
- #121 (Low): A SoundFont sample below 8 kHz plays too high and too fast
- #242 (Low): Stop cuts the One-Shot Sampler's hits with a click
- #376 (Low): The Multi Sampler applies the sustain pedal and All Notes Off ahead of earlier notes in the same block
- #377 (Low): An SFZ root key pushed outside 0–127 by `transpose` plays at the wrong pitch

## 15. Devices placed where the interface would refuse them (4 Medium, 4 Low)

**Shared fix:** One `place_device` rule (one instrument per MIDI track, MIDI effects only on MIDI tracks, no rack in a rack) used by MCP, paste, hot-swap, convert, slice, extract and ungroup.

- #194 (Medium): An assistant can put instruments and MIDI effects where the interface would not
- #236 (Medium): Convert to New MIDI Track can put two instruments on one track
- #265 (Medium): Slice to New MIDI Track can make a track with two instruments
- #404 (Medium): Ungroup on a rack can stack several instruments on one track and drops the chain mix and macros
- #70 (Low): Hot-swap can put an instrument on an audio track, or a second one on a MIDI track
- #284 (Low): Paste Device puts MIDI effects on audio tracks and anything on frozen tracks
- #422 (Low): Extract Chain can make an audio track with MIDI effects, or a track with two instruments
- #423 (Low): Dragging a rack from the browser into a chain nests a rack inside a rack

## 17. Samples decoded or kept more than once (6 Medium, 1 Low)

**Shared fix:** One shared sample cache keyed by path, used by Sets, SoundFonts and SFZ, loading off the UI thread.

- #39 (Medium): A Set with many missing samples can freeze AbleCraft while it opens
- #41 (Medium): Loading a second SoundFont can replace the samples a saved Set uses
- #232 (Medium): Opening a Set decodes the same sample again for every clip that uses it
- #237 (Medium): Dragging a SoundFont or SFZ over an audio track reads the whole file on the UI thread
- #271 (Medium): Every loaded sample is kept in memory twice
- #373 (Medium): Loading a SoundFont decodes the same sample again for every region that uses it
- #239 (Low): Two SoundFont samples differing only in rate are written to the same file

## 18. Sustain pedal, All Notes Off and controller messages (3 Medium, 4 Low)

**Shared fix:** One shared handler for CC 64/120/121/123, bend and mod wheel, used by every built-in instrument.

- #131 (Medium): With the pedal down, a key struck again is cut off at pedal-up
- #132 (Medium): The sustain pedal does nothing on the granular instruments and Cycle Blend
- #396 (Medium): All Sound Off only releases the built-in synths, and Reset All Controllers is ignored
- #50 (Low): With the sustain pedal down, the Duo Synth's held-note list grows without limit
- #248 (Low): String Physics ignores pitch bend and vibrato on notes already sounding
- #249 (Low): Cycle Blend ignores pitch bend, the mod wheel and All Notes Off
- #251 (Low): The granular instruments ignore All Notes Off and All Sound Off

## 16. Opening, importing and exporting (4 Medium, 2 Low)

**Shared fix:** Per-feature fixes in the import and export paths.

- #40 (Medium): Load IR on a return or main track always fails
- #164 (Medium): Import Audio with several files keeps only the last
- #173 (Medium): Collect All and Save collects nothing
- #371 (Medium): Samples from a rack preset without usable drum branches land on MIDI notes 0, 1, 2…
- #241 (Low): A key written with a capital M for major is read as minor
- #387 (Low): Import MIDI File in Session View loses the clips when the Set has no scenes

## 19. Hanging notes (4 Medium, 2 Low)

**Shared fix:** Track sounding notes per output and send note-offs whenever a route, chain, effect or the engine changes or stops.

- #459 (Medium): Every Stop sends Sustain Off and All Notes Off to every MIDI output port
- #460 (Medium): Reopening the output at another sample rate leaves notes hanging on an external synth
- #472 (Medium): Switching off a whole rack leaves notes held by a Latch, Arpeggiator, Note Length or Echo inside it
- #474 (Low): Note-offs from a timed MIDI effect being switched off can come after a later note-on
- #438 (Medium - fixed, not yet verified): Quitting or turning the audio engine off leaves notes sounding on an external synth
- #174 (Low - fixed, not yet verified): The Drum Synth's pads can leave a note held

## 3. Bad values from files reaching the engine (3 Medium, 5 Low)

**Shared fix:** One check when a Set, preset or Live Set is loaded (`Song::sanitize`): clamp pitches, gains, tunings, times and signatures, and drop non-finite values; plus NaN guards in feedback paths.

- #461 (Medium): The Set check limits a zone's tune to ±100 cents, so some SoundFont zones play out of tune
- #469 (Medium): A drum pad or kit-return effect that outputs NaN silences the kit for good
- #476 (Low): The Set check raises very quiet sample zones to -70 dB
- #244 (Medium - fixed, not yet verified): One NaN sample in an impulse response makes the Convolution Reverb output NaN for good
- #122 (Low - fixed, not yet verified): A groove file's values are not checked
- #197 (Low - fixed, not yet verified): The MPE tab freezes the window on a Set with a time signature of 0
- #240 (Low - fixed, not yet verified): Automation point times from a Live Set are not limited
- #297 (Low - fixed, not yet verified): An extreme number in a bar.beat.sixteenth field overflows

## 22. Network Sync (4 Medium, 2 Low, 1 Info)

**Shared fix:** Check and limit packets and peers, agree on tempo and signature, report a failed start.

- #468 (Medium): A forged Network Sync stamp can still freeze the tempo, and now also cuts honest copies off (#27 again)
- #463 (Low): Network Sync drops gossiped addresses on VPNs and LANs with public addresses
- #8 (Info): Anyone on the network can change tempo and start/stop
- #2 (Medium - fixed, not yet verified): Network Sync takes gossiped addresses without limit or check
- #29 (Medium - fixed, not yet verified): A stream of UDP packets stops Network Sync from sending
- #192 (Medium - fixed, not yet verified): A copy joining Network Sync can switch the session to its own tempo
- #368 (Low - fixed, not yet verified): Network Sync shows as on with no error when its thread cannot start

## 28. Group tracks (2 Medium, 3 Low)

**Shared fix:** Treat a group with its members in cut, duplicate, drag and grouping.

- #464 (Medium): A duplicated or pasted group keeps its sidechains on the original tracks
- #71 (Low): Dragging a track header in Session View ignores groups
- #478 (Low): Grouping tracks from two sub-groups of one group takes them out of that group
- #159 (Medium - fixed, not yet verified): Cut on a group track loses the tracks inside it
- #288 (Low - fixed, not yet verified): Duplicate on a group track copies only the empty group

## 32. Audio thread: too much work in one block (1 Medium, 2 Low)

**Shared fix:** Bound the work per block (partitioned convolution, spreading fills, moving windows in blocks).

- #390 (Medium): The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates
- #253 (Low): The spectral effects move their whole input window every sample
- #397 (Low): A burst of notes on a Plucked Duo Synth can overload one audio block

## 36. '1 Bar' stored as a number of beats (1 Medium, 3 Low)

**Shared fix:** Store a 'bar' marker and work out the length from the signature in force.

- #471 (Medium): 'N Bars' launches follow the wrong bars while the arrangement loop is on
- #465 (Low): Sets saved with the old '1 Bar' launch quantization keep a fixed beat grid
- #473 (Low): A Repeat clip with '1 Bar' quantization retriggers every 4 beats, not every bar
- #442 (Low - fixed, not yet verified): Launch Quantization '1 Bar' (Ctrl+9) keeps the bar length from when it was pressed

## 20. Playback, launching and the loop (5 Medium, 1 Low)

**Shared fix:** Engine fixes around clip launch, the loop wrap, reopening the output and chasing.

- #205 (Medium - fixed in part): Reopening the output at another sample rate drops MIDI out, chase and plug-in state
- #470 (Medium): After the output changes sample rate, MIDI clock out stops
- #283 (Medium - fixed, not yet verified): Clicking the beat ruler while playing skips note chasing
- #330 (Medium - fixed, not yet verified): The fix for #319 never takes effect: the loop-end flag is cleared before the wrap
- #353 (Medium - fixed, not yet verified): The loop-end flag can outlive its block and fire a burst of notes on a later wrap
- #355 (Low - fixed, not yet verified): A different clip with the same name, length and note count takes over the playing one mid-clip

## 35. Edits reaching the engine before they are checked (2 Medium, 1 Low)

**Shared fix:** Run the Set check once per edit, before the engine sync.

- #354 (Medium - fixed in part): Edits made without the mouse reach the engine before they are checked
- #457 (Medium): Edits from menus, keys, typed fields and mapped controllers get only the quick repairs again
- #335 (Low - fixed, not yet verified): Edits made without a mouse button held still run the full check every frame

## 37. MCP and scripting: permissions and paths (5 Low)

**Shared fix:** Tighten what an assistant or script may reach (links, Origin/Host, levels and their wording).

- #125 (Low - fixed in part): The single-instance listener can be stalled or made to use up memory
- #126 (Low): On Windows, another user can take over AbleCraft's hand-over pipe
- #458 (Low): Eight idle connections still stop the single-instance listener for good
- #6 (Low - fixed, not yet verified): Access tokens come from a hasher, not the system's random source
- #33 (Low - fixed, not yet verified): Settings > MCP can crash on a hand-edited token

## 38. Comments and process (7 Low, 1 Info)

**Shared fix:** Move or update the comments; keep fixes going through pull requests.

- #467 (Low): Four more doc comments sit on the wrong item
- #329 (Info): The fix commits reached `main` without a pull request
- #145 (Low - fixed, not yet verified): The `TUNE` table is written but never read
- #243 (Low - fixed, not yet verified): A settings doc comment sits on the wrong field
- #359 (Low - fixed, not yet verified): `run_devices`' doc comment starts with a stray line about rack chains
- #399 (Low - fixed, not yet verified): Four doc comments sit on the wrong item
- #449 (Low - fixed, not yet verified): Three doc comments about the command catalog are out of date
- #450 (Low - fixed, not yet verified): The plug-in shutdown comment in `main.rs` sits above the graphics fallback

## 21. MCP: tool behaviour (3 Medium, 4 Low)

**Shared fix:** Per-tool fixes in `mcp.rs`/`mcp_live.rs`.

- #466 (Low): Every MCP message, read-only ones too, makes the next edit run the full Set check
- #195 (Medium - fixed, not yet verified): In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch
- #196 (Medium - fixed, not yet verified): An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state
- #364 (Medium - fixed, not yet verified): `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters
- #365 (Low - fixed, not yet verified): MCP tools count bars from 1 in `live_state` and from 0 everywhere else
- #366 (Low - fixed, not yet verified): An MCP export that outlasts the HTTP wait keeps rendering and blocks every later export
- #446 (Low - fixed, not yet verified): `app.command` answers 'unknown command' for commands that exist but can't run here

## 24. Frozen tracks and Unfreeze (5 Medium, 1 Low)

**Shared fix:** Make Unfreeze restore only what Freeze replaced, give each render a unique file, and refuse edits to a frozen track's devices and clips.

- #475 (Low): Every Freeze and Bounce writes new render files that are never deleted
- #160 (Medium - fixed, not yet verified): Unfreezing after scene edits puts clips in the wrong scenes
- #162 (Medium - fixed, not yet verified): A clip dropped or pasted onto a group or frozen track disappears
- #282 (Medium - fixed, not yet verified): An effect dropped onto a frozen track is lost at Unfreeze
- #400 (Medium - fixed, not yet verified): Freezing a track again overwrites the render that undo steps and duplicates still point to
- #401 (Medium - fixed, not yet verified): Unfreeze throws away the name, group, routing and automation changed while the track was frozen

## 26. Undo steps that flood the history or are empty (2 Medium, 4 Low)

**Shared fix:** Add undo steps only for real edits by the person, and only when something changed.

- #477 (Low): An edit made just after moving a mapped control is merged into the control's undo step
- #79 (Medium - fixed, not yet verified): A rack's Auto Select fills the undo history while you play
- #281 (Medium - fixed, not yet verified): MIDI clock, mapped knobs and control surfaces flood the undo history
- #276 (Low - fixed, not yet verified): The arm shortcut on a return or Main adds an empty undo step
- #386 (Low - fixed, not yet verified): Consolidate Time to New Scene adds an empty scene when there is nothing to consolidate
- #413 (Low - fixed, not yet verified): Snap to Scale adds an undo step and marks the Set unsaved when no note moved

## Fixed, waiting to be verified

Every finding in these groups is fixed. Each needs a test that fails without its fix, or a
try-out in the app, before it is removed from REVIEW.md.

### 23. Keys, shortcuts and selection (1 Medium, 6 Low)

**Shared fix:** Per-command fixes in `command_run.rs`, `actions.rs` and `selkeep.rs`.

- #383 (Medium - fixed, not yet verified): Moving to another track keeps the old track's device number selected
- #179 (Low - fixed, not yet verified): Edit MIDI Map from the menu leaves Key Map on
- #275 (Low - fixed, not yet verified): The solo shortcut does not unsolo return tracks
- #388 (Low - fixed, not yet verified): With a return or the Main track selected, the next- and previous-track keys jump to the wrong track
- #420 (Low - fixed, not yet verified): Options > Edit Key Map opens Settings every time, even when turning Key Map off
- #440 (Low - fixed, not yet verified): Enter in the Arrangement can launch a Session clip
- #441 (Low - fixed, not yet verified): Choosing another Play or Record key in Settings does not free Space or F9

### 27. Tuning and pitch (2 Medium, 1 Low)

**Shared fix:** Route every instrument through the Set's tuning with interpolated cents, and fix the per-instrument pitch maths.

- #138 (Medium - fixed, not yet verified): The granular instruments and Cycle Blend ignore the Set's tuning
- #141 (Medium - fixed, not yet verified): The Hi-Hat and Cymbal Synths move two octaves per octave
- #142 (Low - fixed, not yet verified): String Physics plays low notes sharp at high sample rates

### 29. Time edits (3 Low)

**Shared fix:** Make Cut/Paste/Duplicate/Insert Time carry take lanes, respect the range used and run only in the Arrangement.

- #409 (Low - fixed, not yet verified): Duplicate Time with a time selection moves the loop brace
- #411 (Low - fixed, not yet verified): Copy to Arrangement during a count-in places the clip before the song start
- #445 (Low - fixed, not yet verified): Insert Silence and Paste Time run outside the Arrangement from the menu bar or `app.command`

### 30. Browser (1 Medium, 1 Low)

**Shared fix:** Refresh folder caches on change, open every folder level, move analysis off the UI thread.

- #419 (Medium - fixed, not yet verified): Files added to a Places folder never appear until AbleCraft restarts
- #76 (Low - fixed, not yet verified): Show Similar Files freezes the window while it analyses every sample

### 31. MIDI devices (1 Medium, 2 Low)

**Shared fix:** Open, rescan and wake on MIDI ports correctly.

- #416 (Medium - fixed, not yet verified): On Windows, Rescan MIDI Inputs drops every keyboard that was already connected
- #369 (Low - fixed, not yet verified): A MIDI port plugged in while the inputs open can be opened twice or skipped
- #444 (Low - fixed, not yet verified): If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none

### 33. Plug-in hosting (2 Medium, 1 Low)

**Shared fix:** Run the plug-in shutdown on every exit path and keep folder settings set on purpose.

- #363 (Medium - fixed, not yet verified): The first plug-in folder change of a session rescans the old folders
- #439 (Medium - fixed, not yet verified): The command-line modes can hang on exit after loading a hosted plug-in
- #183 (Low - fixed, not yet verified): After a plug-in was loaded, a window error is lost and the exit code is 0

### 34. Demo Sets (1 Low)

**Shared fix:** Fix the demo data and its text.

- #155 (Low - fixed, not yet verified): The Showcase's Info text gets the Fill's follow action backwards

### 39. Crashed devices (3 Low)

**Shared fix:** Count and retire a device that keeps panicking, and take it out of latency compensation.

- #345 (Low - fixed, not yet verified): A crashed device still counts its latency, so its track is out of time
- #357 (Low - fixed, not yet verified): A device whose `reset()` keeps panicking is retried on every edit, uncounted
- #358 (Low - fixed, not yet verified): A crashed rack keeps running while Delay Compensation counts it as 0
