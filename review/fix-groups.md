# Fix groups

The open findings of [`ISSUES(151).md`](../ISSUES(151).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2026-12-30 19:28 UTC: every finding of `ISSUES(151).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (6 High, 8 Medium, 6 Low)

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
- #1211 (High - fixed, not yet verified): The macOS Intel package can't be made: the disk image runs out of space, so no platform gets a release
- #1305 (High - fixed, not yet verified): Uninstalling on Windows can delete the script the person was still writing, although the question says their scripts are not touched
- #1307 (Low - fixed, not yet verified): Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word
- #1308 (Low - fixed, not yet verified): After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone
- #1309 (Low - fixed, not yet verified): The Linux install reports success but installs nothing usable when the chosen folder already holds a folder named `ablecraft`

## 46. Imported and collected files (1 High)

**Shared fix:** Keep what a file says exactly: paths of missing samples, start markers, deactivated notes, distinct samples.

- #717 (High): Drum kits that were put in stopped making their sound after an update

## 12. Command line and startup (1 Medium, 1 Low)

**Shared fix:** One argument parser with clear errors, used by every mode.

- #688 (Low - fixed, not yet verified): Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log
- #1303 (Medium - fixed, not yet verified): AbleCraft crashes at startup when any argument isn't valid Unicode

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

## 70. Audio devices that go away or change (2 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged

## 76. Plug-in hosting (2 High, 2 Medium)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes
- #1213 (High - fixed, not yet verified): Grouping a hosted plug-in into a rack while it runs puts its patch back to the one last stored in the Set, or to its defaults if none was stored
- #1266 (High - fixed, not yet verified): A hosted plug-in's sound can be lost or reset when its track or device is deleted and brought back with Undo, or when it is duplicated or copied
- #1278 (Medium - fixed, not yet verified): Closing AbleCraft after changing a sound only in a plug-in's own window can lose that sound without asking. read_engine writes the window's parameter edits straight into the Set but never marks it modified

## 79. Files keep everything and say what is missing (1 High, 5 Medium, 2 Low)

**Shared fix:** Save the whole device or refuse; report what was left out.

- #1210 (Low - fixed, not yet verified): A rack preset saved between the first #1090 fix and 2ba86ae7 still loads with its old Set's sidechain and modulator ids
- #1234 (Medium - fixed, not yet verified): A drum pad in a Live Set that plays a synth, or a sampler inside an Instrument Rack, loses devices without a word
- #1237 (Medium - fixed, not yet verified): An SFZ zone whose sample isn't found is dropped for good
- #1238 (Medium - fixed, not yet verified): An older device preset (version 1) whose sample can't be opened loses the sample's path
- #1242 (Low - fixed, not yet verified): Dropping in a rack or device preset (.adg/.adv) with missing samples says nothing about them
- #1243 (Medium - fixed, not yet verified): On Linux and macOS, an empty `XDG_CONFIG_HOME` makes AbleCraft keep its settings, autosaves and libraries in whatever folder it was started from
- #1283 (High - fixed, not yet verified): Opening a Multi Sampler zone whose sample file is missing wipes the zone's End and then its Start, without anyone touching them
- #1296 (Medium - fixed, not yet verified): Tags a person adds to a sample disappear or land on other files when samples share a name

## 80. Audio to notes, grooves and tempo lanes (1 Medium, 3 Low)

**Shared fix:** Use the clip as it is heard: warp, tempo lane, transpose, gain, groove origin.

- #1208 (Low - fixed, not yet verified): Extract Groove misses a hit exactly at the start of the clip
- #1235 (Medium - fixed, not yet verified): An unwarped audio clip that is transposed or detuned in a Live Set opens with the wrong start and length
- #1244 (Low - fixed, not yet verified): Extract Groove counts notes that are switched off
- #1245 (Low - fixed, not yet verified): Convert Drums to MIDI can put a drum note at the start of a clip where nothing is hit

## 84. Selection, clipboard and paste (3 Medium, 4 Low)

**Shared fix:** Act on exactly what is picked and paste where the mark is.

- #1206 (Low - fixed, not yet verified): The note editor's insert mark stays when another clip is shown, so pasted notes can land past a shorter clip's end
- #1207 (Low - fixed, not yet verified): An assistant's edit lets go of the locator the person picked
- #1268 (Medium - fixed, not yet verified): Dropping several audio files from the desktop on an Arrangement track keeps only the last one
- #1269 (Medium - fixed, not yet verified): Delete can remove the clips in an old time selection instead of what was picked last
- #1270 (Medium - fixed, not yet verified): Commands act on a clip that is not on screen after switching between Session and Arrangement, because the picked clip survives the switch
- #1276 (Low - fixed, not yet verified): Paste Bounced Audio can render a clip through an unrelated track after another Set is opened. clip_src keeps the old Set's track uid, and the new Set can have a different track with that uid
- #1298 (Low - fixed, not yet verified): Edit > Delete is greyed out for a picked device on Main or a return track, although the Delete key removes it and Cut and Copy are enabled

## 89. Release publishing (1 Medium, 2 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1306 (Medium - fixed, not yet verified): The Rust cache holds nothing, so every CI job compiles all dependencies from scratch
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open

## 90. Copies and stranded comments (10 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1209 (Low - fixed, not yet verified): A doc line about Audio Quantize sits on another test
- #1311 (Low - fixed, not yet verified): The choice of what a MIDI effect does to the block's notes is written out three times
- #1312 (Low - fixed, not yet verified): The new Device::each_deep repeats the walk through rack chains and kit returns that five nested functions in the same file still write by hand
- #1313 (Low - fixed, not yet verified): The new Track::each_clip_mut writes out once more the list of a track's clips that seven other places spell out as one long iterator chain
- #1314 (Low - fixed, not yet verified): Six tests cut one routine out of the Windows setup script with the same split expression
- #1315 (Low - fixed, not yet verified): click_track_menu builds its own headless window, text search and mouse click although testui::Harness already does all three
- #1316 (Low - fixed, not yet verified): The new clip editor tests write the move, press and release frames of a click by hand three times
- #1317 (Low - fixed, not yet verified): Tests spell out a whole tempo lane point by point although editops' tests already have a tempo_lane helper
- #1318 (Low - fixed, not yet verified): Three new tests look a device's control up by hand instead of calling Device::get
- #1319 (Low - fixed, not yet verified): The new empty-band sample test makes its temp folder by hand instead of with TestDir. a_sample_in_the_empty_band_goes_on_the_timeline (app.rs:13746-13756) joins temp_dir with the process id, creates the folder and removes only the file at the end; the other tests were moved to test_dir::TestDir in #873 and #905

## 68. Notes and controllers in the engine (6 Medium, 2 Low)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1212 (Medium - fixed, not yet verified): Notes sent to outside gear are cut after about a millisecond when they come from another track, or are held by Latch, Note Length or Echo
- #1214 (Medium - fixed, not yet verified): Pressing Back to Arrangement while playing silences held notes on every track, including tracks that were already playing the arrangement
- #1215 (Medium - fixed, not yet verified): Moving the playhead while a note sounds leaves silence if the new place is inside a long note of the same pitch
- #1219 (Medium - fixed, not yet verified): A note passed from another track hangs if the receiving track stops hearing its input while the note is down
- #1221 (Medium - fixed, not yet verified): A drum kit inside an instrument rack plays its pads without their own effects, sends and return chains
- #1225 (Low - fixed, not yet verified): A delay or reverb in a rack chain that was muted or soloed out plays its old tail when the chain comes back
- #1226 (Low - fixed, not yet verified): A CC Control in a muted or soloed-out chain of a MIDI effect rack still sends its controllers to the instrument
- #1271 (Medium - fixed, not yet verified): A note played on the computer keyboard can sound on after its key is let go. handle_keys skips key releases while a text field or Rename is active, while Ctrl or Alt is held (7613), and after the computer keyboard is switched off (7753). release_stuck_notes only covers loss of window focus

## 66. Session launch, stop and recording state (4 Medium)

**Shared fix:** Launches, stops and Set changes finish what is running first.

- #1216 (Medium - fixed, not yet verified): A clip or scene launched during a count-in from the Set's start begins at once instead of on the bar
- #1217 (Medium - fixed, not yet verified): With Network Sync on and other copies playing, starting the transport by launching a clip or scene plays it out of step with them
- #1220 (Medium - fixed, not yet verified): Audio drops out for up to 63 samples whenever a session clip is replaced or stopped in the middle of a block, which is heard as a click
- #1258 (Medium - fixed, not yet verified): Continue Playback (Shift+Space) starts from the insert marker, exactly like Play, instead of carrying on from where playback stopped

## 69. MIDI clock, metronome and position (2 Medium, 1 Low)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1218 (Medium - fixed, not yet verified): After a count-in from the Set's start, plug-ins and devices are told a sample and seconds position that is ahead by the whole count-in
- #1222 (Medium - fixed, not yet verified): Hardware following AbleCraft's MIDI clock runs one clock tick late, about 21 ms at 120 BPM. After Start or Continue, the first timing clock marks the position itself, but `clock_acc` starts at `passed` (0 on a sixteenth), so the first tick goes out 1/24 beat after the downbeat
- #1223 (Low - fixed, not yet verified): The metronome misses or fails to accent the loop's first beat when the loop's length isn't a whole number of clicks or bars

## 67. Delay Compensation for keys and cue (1 Low)

**Shared fix:** Work the lags out for every path, kit returns too.

- #1224 (Low - fixed, not yet verified): A sidechained effect in a drum kit's return chain ducks too early when a pad has an effect with latency

## 65. Renders for freeze, bounce, export and consolidate (4 Medium, 1 Low)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1227 (Medium - fixed, not yet verified): Freezing or bouncing a session MIDI clip ignores its launch Velocity setting, so it comes out louder or softer than it played
- #1256 (Medium - fixed, not yet verified): Consolidating clips whose envelopes have bent (Alt+dragged) segments straightens the bends, so the sound changes
- #1257 (Low - fixed, not yet verified): Consolidating a time range that holds only deactivated audio clips replaces them with a new, active, silent audio file
- #1259 (Medium - fixed, not yet verified): When Consolidate fails to render or write the audio, the person is told 'No clips there to consolidate' instead of the real error
- #1294 (Medium - fixed, not yet verified): The crossfader's position is not part of the Set

## 72. Scripts: limits and isolation (2 Medium)

**Shared fix:** Count all of a run's time; versions can't be from another run.

- #1228 (Medium - fixed, not yet verified): An assistant's script_write can replace what the person typed, even though the version check is meant to stop that
- #1231 (Medium - fixed, not yet verified): A script can run far past its 10 s limit and keep the window sluggish

## 74. Network Sync and assistant connection (2 Medium, 1 Low)

**Shared fix:** Compare positions in a unit both sides share.

- #1229 (Medium - fixed, not yet verified): Network Sync pulls copies out of step when one Set's bar isn't a whole number of beats (7/8, 5/8) and another's bar is different
- #1267 (Medium - fixed, not yet verified): Following an external MIDI clock can change the tempo on screen while playback keeps the old one. follow_clock calls tempo_outside_history, which changes the Set but does not hand it to the engine
- #1277 (Low - fixed, not yet verified): Opening a Set can be refused with "the Set on screen changed while it loaded" although nobody edited anything

## 83. Song model checks and references (1 High, 3 Medium)

**Shared fix:** Range-check what files hold; scale every beat a clip stores.

- #1230 (Medium - fixed, not yet verified): A MIDI file with an enormous track name can freeze AbleCraft or use up its memory when imported
- #1254 (High - fixed, not yet verified): A Set file with a huge launch quantization freezes the audio engine and then the window as soon as a clip or scene is launched
- #1255 (Medium - fixed, not yet verified): Changing the Seg
- #1292 (Medium - fixed, not yet verified): Extract Chain turns a silenced chain back on

## 73. Tool arguments (1 Medium)

**Shared fix:** One argument check on every path, nested values too.

- #1232 (Medium - fixed, not yet verified): Wrongly typed values inside a note are silently replaced by defaults, so an assistant or script can write a clip with every note in the wrong place

## 92. Clips and views drawn (1 High, 2 Medium)

**Shared fix:** Draw and scroll only what is on screen, on the same grid as the bars.

- #1233 (High - fixed, not yet verified): A long arrangement clip whose sample is missing can freeze the window
- #1280 (Medium - fixed, not yet verified): The mixer under the Arrangement and in the Second Window cannot be scrolled sideways, so tracks past its right edge cannot be reached there. mixer_row places its strips by session_scroll_x, but only the Session View's own drawing changes or limits that value
- #1282 (Medium - fixed, not yet verified): After a time signature change, clips, selections and the loop can snap to places beside the drawn bar lines. snap rounds to multiples of the grid counted from beat 0, while the bar lines (501-512) restart at each signature change

## 78. SFZ and SoundFont playback rules (3 Medium, 1 Low)

**Shared fix:** Read the opcodes as the format says.

- #1236 (Medium - fixed, not yet verified): SFZ regions meant only for legato playing sound on every note, on top of the normal ones
- #1239 (Low - fixed, not yet verified): SFZ files that write `loopmode` instead of `loop_mode` don't loop as asked
- #1240 (Medium - fixed, not yet verified): SFZ instruments that shift their keys with `note_offset` or `octave_offset` in `<control>` load on the wrong keys
- #1241 (Medium - fixed, not yet verified): SFZ regions with `pitch_keycenter=sample` or `pitch_keytrack=0` play at the wrong pitch

## 81. Filters, gain and tuning in devices (1 High, 3 Medium)

**Shared fix:** Account for loop delay and gain.

- #1246 (High - fixed, not yet verified): The Chorus in Ensemble mode gets louder and louder without end when Feedback is near its top
- #1247 (Medium - fixed, not yet verified): Duo Synth's Plucked engine plays sharp, more so on higher notes and at brighter Shape settings
- #1248 (Medium - fixed, not yet verified): Cycle Blend can turn a sample with a DC offset into a loud DC-like sound, or into silence
- #1249 (Medium - fixed, not yet verified): Resonant Body gets much louder and more distorted the lower Tune is, and at higher sample rates

## 82. Voices, tails and state in devices (1 Medium, 1 Low)

**Shared fix:** Release and level followers behave as their settings say.

- #1250 (Medium - fixed, not yet verified): The Bus Compressor's Auto release holds the level down for over a second after a single short peak
- #1251 (Low - fixed, not yet verified): Letting go of an Electric Piano key can make the note ring longer than holding it

## 85. Note, envelope and marker editing (3 Medium, 5 Low)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1252 (Medium - fixed, not yet verified): The Quantize note tool squashes short notes to almost nothing
- #1260 (Low - fixed, not yet verified): Dragging a warp marker that sits between two close neighbours can put it past the next marker, so the audio jumps backwards there
- #1273 (Low - fixed, not yet verified): Launching a scene that has a tempo or time signature adds an undo step and clears Redo even when the Set already has those values
- #1274 (Low - fixed, not yet verified): Playing notes in record mode makes empty undo steps when no track actually records them. record_note calls changed() at its end even when its list of recording tracks is empty
- #1279 (Medium - fixed, not yet verified): Dragging several selected notes to the edge of the editor flattens the chord or phrase
- #1281 (Low - fixed, not yet verified): The crossfader A and B buttons do nothing on a MIDI track without an instrument, yet each click adds an empty undo step. mixer_strip's branch for such tracks copies back only mute, solo and arm, while strip_buttons still draws the A/B buttons and changes nt.xfade
- #1293 (Medium - fixed, not yet verified): Dragging the Pitch box in the clip panel flattens a chord at the end of the note range
- #1299 (Low - fixed, not yet verified): Add Interval can freeze the window on a clip with very many notes

## 71. Per-block work and modulation (1 Medium)

**Shared fix:** No allocation per block.

- #1253 (Medium - fixed, not yet verified): The Bounce MIDI effect asks for memory on the audio thread in every block, even with no notes playing

## 91. Recording keeps the take (5 High, 3 Medium)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1261 (Medium - fixed, not yet verified): Turning the audio engine off while recording leaves the recording half open, so the next recording goes into the old take
- #1262 (High - fixed, not yet verified): Recording into a playing Session clip with Overdub off (the default) keeps only the last-released note of a chord or overlapping legato phrase. record_note erases every clip note that overlaps the finished note, including notes recorded a moment earlier in the same pass
- #1263 (High - fixed, not yet verified): Pressing Stop while recording throws away MIDI notes still held down, so a held final chord is never recorded. stop() and stop_pressed() (2290) clear rec_notes without writing them
- #1264 (High - fixed, not yet verified): Opening another Set or making a new one while audio is being recorded loses the take, or puts it in the wrong Set. fresh_set_view only stops the engine
- #1265 (High - fixed, not yet verified): Quitting or opening another Set during an audio recording can lose the take without a question
- #1272 (Medium - fixed, not yet verified): Capture MIDI gets wrong note times when the tempo changes while the transport is stopped. idle_clock multiplies all the time since AbleCraft started by the current tempo, so a small tempo change shifts every later stamp by many beats
- #1275 (Medium - fixed, not yet verified): Recording in a newly opened Set can add notes to one of its existing takes instead of starting a new one. replace_song clears neither take_pass nor rec_notes, which stop() does clear, and track uids are reused between Sets
- #1284 (High - fixed, not yet verified): Choosing Don't Save and then cancelling the Open file picker leaves the changed Set marked as saved

## 86. Script editor (2 Medium)

**Shared fix:** The editor keeps the text safe and shows what matters.

- #1285 (Medium - fixed, not yet verified): Use It on an assistant's proposal replaces the person's unsaved script with no question
- #1287 (Medium - fixed, not yet verified): After a script prints as many lines as the output list keeps, everything that follows is dropped, including the error line and the list of changes

## 93. Panels: everything can be reached (4 Medium, 5 Low)

**Shared fix:** A row that does not fit scrolls; the edge or control under the pointer is the one that acts.

- #1286 (Medium - fixed, not yet verified): The Automation Arm button does nothing
- #1288 (Medium - fixed, not yet verified): Only the first few stored macro variations of a rack can be reached
- #1289 (Medium - fixed, not yet verified): A device inside a rack chain shows only the controls that fit; the rest can't be seen, edited or mapped to a macro there
- #1290 (Medium - fixed, not yet verified): Effects on a drum pad past the first few can't be reached
- #1291 (Low - fixed, not yet verified): The high edge of a narrow key, velocity or chain-select zone can't be dragged
- #1295 (Low - fixed, not yet verified): Ctrl + wheel zoom in the sample view runs away from the pointer instead of zooming around it
- #1297 (Low - fixed, not yet verified): Turning the wheel over a menu or floating window also scrolls the panel beneath it, and in a drum kit it changes the Set
- #1300 (Low - fixed, not yet verified): The clip panel shows Global for a clip whose own launch quantization is 4 Bars, 8 Bars or a triplet
- #1301 (Low - fixed, not yet verified): The Auto Pan's display shows the wrong speed

## 88. Checks that measure or pass on nothing (1 Medium, 1 Low)

**Shared fix:** Tests share no program-wide state.

- #1302 (Medium - fixed, not yet verified): The full test run can fail at random because two tests write to the program-wide tuning table while other tests render with it
- #1304 (Low - fixed, not yet verified): The PDF manual prints a question mark where the text names the ▶ button
