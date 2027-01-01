# Fix groups

The open findings of [`ISSUES(192).md`](../ISSUES(192).md), sorted into groups that share a cause, so each
group can be fixed in one change. Every open finding is in exactly one group; the Work list stays
the record of each finding's status. A group keeps its number for good, so the refactor log can
refer to it. A fixed finding stays in its group, marked, until it is verified; then it leaves the
group, and a group with nothing left is deleted. Give a new finding a group when it is recorded.

As of 2027-01-01 06:55 UTC: every finding of `ISSUES(192).md` in its group.

Groups with open work are listed by their highest open priority, then by how much is open.

## 2. Release packaging (5 High, 12 Medium, 9 Low)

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
- #1305 (High - fixed, not yet verified): Uninstalling on Windows can delete the script the person was still writing, although the question says their scripts are not touched
- #1307 (Low - fixed, not yet verified): Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word
- #1308 (Low - fixed, not yet verified): After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone
- #1785 (Low - fixed, not yet verified): On Linux a changed AbleCraft icon never reaches people who already have an older one
- #1825 (Low): A licence file added to a vendored library that had none isn't built into the program until something else makes the build script run again
- #1858 (Medium): The Mac app says it runs on macOS 11, but its C++ code (Luau) is probably compiled for the build machine's macOS 15
- #1859 (Medium): An install into a new folder that stops half way is forgotten, and a later update makes a second copy
- #1866 (Medium): Unticking 'Open .ablecraft Sets with AbleCraft' in an update does nothing
- #1867 (Medium): An AppImage or Linux archive made in WSL from a Windows checkout carries a menu entry with Windows line endings. .gitattributes fixes the endings of *.sh only, so with core.autocrlf on, assets/linux/ablecraft.desktop and ablecraft-mime.xml are checked out with CRLF (they are in this folder now)
- #1868 (Low): One short network fault while fetching the packing tools fails the Linux job, and that commit then gets no release
- #1869 (Low): A copy that fails half way leaves a partial `ablecraft.new` in the install folder, and `--remove` doesn't take it away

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

## 40. Desktop registration and single instance (2 Low)

**Shared fix:** Write the shared desktop files atomically and escaped, and fall back when the file system has no hard links.

- #700 (Low - fixed, not yet verified): On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it)
- #1356 (Low - fixed, not yet verified): On Windows, opening a Set from Explorer while the program runs may leave its window behind the others

## 64. Script window (1 Low)

**Shared fix:** one sandboxed script engine behind both the window and the assistant's tools: one undo step, a trial run, limits

- #1045 (Low - fixed, not yet verified): a Script window where the person and the AI write and run the same scripts

## 70. Audio devices that go away or change (4 Medium)

**Shared fix:** A lost or invalid stream, in or out, is opened again.

- #220 (Medium - fixed, not yet verified): After the output device changes rate, recording runs at the wrong speed again
- #1052 (Medium - fixed, not yet verified): Sound card input never comes back after its device is unplugged
- #1334 (Medium - fixed, not yet verified): On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's
- #1335 (Medium - fixed, not yet verified): On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format

## 76. Plug-in hosting (2 Medium, 1 Low)

**Shared fix:** Same plug-in under either id; plug-in window keys respect modifiers.

- #1085 (Medium - fixed, not yet verified): Keyboard shortcuts used in a plug-in's window also play notes
- #1736 (Medium): A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened
- #1767 (Low - fixed, not yet verified): Two plug-ins can still have the same name in the browser, though the doc comment on `plugin_labels` says copies can be told apart

## 89. Release publishing (3 Low)

**Shared fix:** Each commit gets its own release, published and marked Latest by a check that fails loudly.

- #1185 (Low - fixed, not yet verified): The newest commit's release can be dropped when an older run is re-run or Build is started by hand
- #1310 (Low - fixed, not yet verified): A deleted branch's fix-list issue can come back open and stay open
- #1871 (Low): A compiler help text of several lines breaks the fix list's layout

## 88. Checks that measure or pass on nothing (2 Medium, 18 Low)

**Shared fix:** Tests share no program-wide state.

- #1741 (Low): `a_take_begun_while_playing_keeps_what_was_played` passes with `p.count_in.is_some()` taken out of `played_on`
- #1742 (Low): `a_looped_note_sounds_on_behind_effects_that_move_it` passes with `again_after_its_off` taken out of MIDI Echo (src/engine.rs:2362)
- #1743 (Low): `a_clock_in_bunches_is_followed` passes with the longer count for bunched clocks (`if bunched { 49 } else { 25 }`) taken out
- #1744 (Low): `a_move_is_written_where_it_is_heard` passes with `write_rides` back at the transport's own place, and no test covers the locator (`App::locator_beat`, src/app.rs): only `ride_frame` is held
- #1745 (Low): `a_plug_in_is_found_without_a_scan` calls `reach`, not `create`: it passes with `reach_here(id)?` taken out of `create`, and no test loads one real bundle through `know`
- #1748 (Low): Each run of the tests leaves empty files in the temp folder for good: 19 single-*.lock on Windows, 16 and some 15 ablecraft-test-*.sock on Linux
- #1749 (Low): The Sample End test still takes NaN for silence (f32::max over the device's own output), as do some silence checks on the engine's output, though #1652's Fixed line says all such tests were changed
- #1826 (Low): The stress report still counts devices that were refused as edits made
- #1827 (Low): The Delay Compensation tests pass when the delayed sound is NaN. `differs` keeps only blocks where `(a - b).abs() > by`, which is false for NaN. Both `the_mixer_moves_with_the_sound_it_holds` and `an_export_moves_its_mixer_with_the_sound` rest on it
- #1828 (Low): The same tests overlook up to 12 wrong blocks anywhere in the sound, as long as none of them are neighbours
- #1829 (Low): `a_delay_turned_while_it_sounds_doesnt_crackle` passes when one channel's sound is broken
- #1830 (Low): `a_reset_lets_the_pedal_up` says it covers every instrument, but never checks that one makes a sound
- #1831 (Low): `two_notes_on_one_frame_both_end` passes when one of the two notes is never played
- #1832 (Low): `a_new_autosaves_folder_waits_for_the_next_start` doesn't test its 'nothing changed' half
- #1860 (Medium): An export that fails can pass the Linux check
- #1861 (Medium): A hang counts as a pass in the check that an unwritable picture fails
- #1862 (Low): On Windows the MCP check can report a failure that isn't there when an answer holds certain non-English letters
- #1863 (Low): A click step with an extra or misspelt word doesn't stop the run, although the header says a step it doesn't know does
- #1864 (Low): When the Escape after a click isn't carried out, the run still ends well
- #1865 (Low): A check given a wrong program path leaves its temporary home behind, with the token in its config.toml

## 96. Live Sets, racks and presets come in whole (8 Medium, 2 Low)

**Shared fix:** Read what the file holds in every layout it uses, and name in the notes what is left out.

- #1530 (Medium): The clip envelopes of an unwarped audio clip may run at the wrong speed
- #1531 (Low): Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows
- #1769 (Medium - fixed, not yet verified): A Sampler with several samples from a Live Set plays transposed twice as far as in Live
- #1770 (Medium - fixed, not yet verified): Drum Rack pads from a Live Set lose the volume, pan and envelope set in each pad's Simpler, and nothing says so
- #1771 (Medium - fixed, not yet verified): Follow actions in a Live Set are dropped without a word, so Session clips that chained into each other just loop
- #1772 (Medium - fixed, not yet verified): Crossfader assignments in a Live Set are lost silently, so a track assigned to A or B is heard wherever the crossfader stands
- #1773 (Medium - fixed, not yet verified): A Live Drum Rack's return chains (a shared reverb or delay inside the rack) and the pads' sends to them vanish, with no note
- #1774 (Medium - fixed, not yet verified): Tuning on a pad that uses Live 12's Drum Sampler (the DrumCell element) is ignored, so the pad plays at the sample's own pitch
- #1775 (Medium - fixed, not yet verified): Automation that can't be carried over from a Live Set disappears without being listed
- #1784 (Low - fixed, not yet verified): Opening a Live Set can overstate how many samples are missing

## 91. Recording keeps the take (2 High, 1 Medium)

**Shared fix:** A running take or held note is finished before anything stops, closes or replaces the Set.

- #1738 (Medium): An audio take begun within Delay Compensation's wait after the loop wraps, or after a move of the playhead, leaves out what was played to the sound from before it, while the MIDI take keeps it (said in the fix of #1506)
- #1813 (High - fixed, not yet verified): Pressing Stop (Space, a mapped key, a control surface, MIDI clock Stop or Network Sync) while recording audio into a Session slot starts playback again at once
- #1815 (High - fixed, not yet verified): A recording that couldn't be written to disk can be lost for good when its clip is on the clipboard

## 68. Notes and controllers in the engine (1 High, 2 Medium)

**Shared fix:** Every note that starts is let go exactly once, when nothing owns it any more.

- #1607 (High - fixed, not yet verified): Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did'
- #1737 (Medium - fixed, not yet verified): Splitting a clip whose left edge was trimmed into a held note starts that note at the cut, though it was not heard before
- #1755 (Medium - fixed, not yet verified): Changing a track's MIDI To port or channel while a note with expression plays leaves the old hardware synth bent and with a 12-semitone bend range, and the new one plays the bends at the wrong size

## 71. Per-block work and modulation (4 Medium)

**Shared fix:** No allocation per block.

- #1739 (Medium - fixed, not yet verified): `AudPos::wind_to` takes the mean of the Transposition envelope over the beats and multiplies it by all the seconds, which is right only at one tempo
- #1751 (Medium - fixed, not yet verified): Starting, looping or moving the playhead in an unwarped audio clip with a detailed Transposition envelope can cause a dropout
- #1754 (Medium - fixed, not yet verified): A modulator mapped to a control inside a rack does nothing when that control is also mapped to one of the rack's macros
- #1756 (Medium - fixed, not yet verified): Most timed MIDI effects ask for memory on the audio thread the first times they play, which the project's audio-thread rule in ISSUES(192).md forbids ('The audio thread never allocates')

## 67. Delay Compensation for keys and cue (4 Medium)

**Shared fix:** Work the lags out for every path, kit returns too.

- #1740 (Medium - fixed, not yet verified): Older than these fixes: a return's send to a later return is taken after the return's own Delay Compensation wait, and the later return waits again, so that sound comes late by the slowest return's hold-up
- #1753 (Medium - fixed, not yet verified): Effects and modulators that follow the song's position (Pump, synced Auto Filter, Stutter, synced LFO) move ahead of the sound on groups, returns, Main and tracks taking audio from another, whenever Delay Compensation makes that sound wait
- #1816 (Medium - fixed, not yet verified): With Automation Arm on and Delay Compensation waiting, a fader or pan held over the loop's end jumps back to its old value at the start of each pass
- #1822 (Medium - fixed, not yet verified): While the song plays with Delay Compensation, Next Locator can skip the locator about to be heard, and Previous Locator can go to one not heard yet

## 74. Network Sync and assistant connection (2 Medium, 3 Low)

**Shared fix:** Compare positions in a unit both sides share.

- #1732 (Low): The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested
- #1762 (Medium - fixed, not yet verified): One line that isn't valid UTF-8 ends the `--mcp-stdio` bridge for good
- #1763 (Low - fixed, not yet verified): A batch sent through the bridge gets no answer when AbleCraft can't be reached or MCP is off
- #1766 (Low - fixed, not yet verified): `ablecraft --mcp` still refuses requests that the running app takes since #1691
- #1820 (Medium): With Network Sync on, Session Record from a stopped transport can leave the Arrangement out of step with the other copies

## 104. Export from the command line (1 Medium, 2 Low)

**Shared fix:** The export takes what the window opens, waits for what it needs and fails on what the file would lack.

- #1747 (Low): --export still refuses a Set because of samples or plug-ins on a track that Solo on another track silences
- #1782 (Medium - fixed, not yet verified): --export can refuse a Set over a sample or plug-in that isn't heard because another rack chain or drum pad is soloed
- #1824 (Low): An error message sent to a closed pipe still ends the program with a panic and exit code 101 instead of its own code

## 99. Commands act on what is shown and picked (1 Medium, 3 Low)

**Shared fix:** One check for what a command works on; no Undo step when nothing changes.

- #1731 (Low): Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise)
- #1810 (Low): Automation Mode can stay switched on with no automation lane showing
- #1817 (Medium): Grouping a device into a rack while Hot-Swap is on makes the next preset land in the wrong place, and for an instrument it replaces the whole new rack
- #1850 (Low): Edit > Solo Track is greyed while a return track is selected, although the command works there

## 100. Panels: readable, scrolling and only edits count (2 Medium, 6 Low)

**Shared fix:** Text is drawn in a colour that stands out and wraps; looking around is no edit.

- #1746 (Low): Some controls drawn once per row still have one name for all: a rack's Chain Activator and Chain Solo (201), the clip panel's Section Title and Section Fold (src/clippanel.rs 276), a kit chain's Choke (src/kitview.rs 360) and the Arrangement's Fold Group (src/arrange.rs 2697)
- #1842 (Medium): A short trackpad swipe over the tempo, the time signature or a position field in the control bar changes it by many steps
- #1846 (Medium): Grabbing an EQ band's handle a little off its centre makes the band jump as the drag starts
- #1849 (Low): Slice can give the wrong reason when it does nothing
- #1854 (Low): On a Mac the control bar shows the wrong shortcut keys
- #1855 (Low): Export can say a short loop is "0 bars" long
- #1856 (Low): When exactly one slice is left over, the message reads "the last 1 slices had no key left and are not there"
- #1857 (Low): In the MIDI Mappings window, the ✕ button's hover text says "Unmap this key" although it removes a MIDI control

## 95. Tests that fail by chance or only on GitHub (5 Low)

**Shared fix:** A test depends on nothing but what it sets itself.

- #1733 (Low): Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice
- #1734 (Low): The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock
- #1735 (Low): Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock
- #1833 (Low): `the_linux_check_sees_a_refused_call` may fail now and then on Linux with 'Text file busy'
- #1870 (Low): mcp-check-test.py can fail now and then because two of its side-by-side checks pick the same port

## 69. MIDI clock, metronome and position (2 Medium)

**Shared fix:** Positions before 0, after a wrap and at Start are worked out from the real beat.

- #1750 (Medium - fixed, not yet verified): A track set to play early on a hardware synth loses its lead, and an External Instrument plays late, when another track sends to the same MIDI port and channel with a longer wait
- #1758 (Medium - fixed, not yet verified): An external MIDI clock at the slowest tempos is never followed

## 101. Track Delay (1 Medium)

**Shared fix:** The wait for a track that plays early is counted once on every path, and in the click and the export.

- #1752 (Medium - fixed, not yet verified): A positive Track Delay does nothing to a track that plays a hardware synth through MIDI To, although a negative one works

## 90. Copies and stranded comments (9 Low)

**Shared fix:** One helper for each copy; each comment above what it describes.

- #1757 (Low - fixed, not yet verified): The description of `publish` stands on the wrong function
- #1802 (Low): A few comments and lines no longer match the code and can mislead the next person
- #1811 (Low): The demo Set's 'Chords' clip has a note outside the Set's own scale
- #1812 (Low): A comment says 'everything fades out over the last eight bars', but only the Pad and the Keys do
- #1834 (Low): The golden test's header and `docs/AUDIO-MATHS.md` no longer say what the recording is
- #1872 (Low): a_take_begun_while_playing_keeps_what_was_played (lines 716-730) repeats the Set-up of takes_land_where_they_were_played (lines 571-586): the rec-1506 TestDir, an empty Song at 120 BPM, app.path, driver_comp_ms/record_quant at 0, the MIDI, audio and other tracks, arming, monitor, delay_ms and the spectral_blur device
- #1873 (Low): The code that finds the clicks in a recorded take (quiet counter, threshold 0.02, gap of 6,000 samples, filter_map, collect) is written three times: lines 675-680, 802-807 and 908-914
- #1874 (Low): answer() and answered() (lines 9-22) are copies of the two helpers in src/files_tests.rs:10-24, down to the comment. files_tests takes &Path instead of PathBuf, and its answered() also calls app.finish_edit()
- #1875 (Low): Making a playable plug-in from a Device (fx::create, set_param for every parameter of d, prepare(48_000.0, 480, 2)) is the same 5 lines in three new tests: src/panel_tests.rs:498-502, src/panel_tests.rs:532-536 and src/interface_tests.rs:421-425. effect_tests::device is close but is private to that file, takes a list of settings rather than a Device, and prepares for 512 frames

## 73. Tool arguments (2 Medium, 1 Low)

**Shared fix:** One argument check on every path, nested values too.

- #1759 (Medium - fixed, not yet verified): An assistant or script that gives `add_clip` a negative bar overwrites what is at the start of the Arrangement
- #1760 (Medium - fixed, not yet verified): An assistant or script that selects an empty Session slot gets no slot selected, so its next action works on something else
- #1761 (Low - fixed, not yet verified): Notes written past a clip's end are counted as written but never play, and the answer doesn't say so

## 103. Assistant and script requests (1 Medium, 1 Low)

**Shared fix:** What is asked is what happens: nothing given is ignored or taken for something else.

- #1764 (Medium - fixed, not yet verified): Settings > MCP promises that assistants never open AbleCraft's dialogs, but at 'Play & navigate' they can
- #1765 (Low - fixed, not yet verified): The Allow window tells the person the wrong way to take back an assistant's undo

## 86. Script editor (5 Low)

**Shared fix:** The editor keeps the text safe and shows what matters.

- #1768 (Low - fixed, not yet verified): A script's error can be shown cut short and with the wrong line marked
- #1837 (Low - fixed, not yet verified): A script that doesn't compile now shows its error in the dim colour instead of red
- #1838 (Low - fixed, not yet verified): The Script window can keep saying "Not run: ..." after an AI assistant's later run has worked
- #1840 (Low): A script just opened can be shown as failed, or as done, because of the script that was running before it
- #1841 (Low): After Use It takes the assistant's version of a script, the old script's result and error still stand over the new text

## 79. Files keep everything and say what is missing (3 Medium, 2 Low)

**Shared fix:** Keep the path of what is missing and name what is left out.

- #1776 (Medium - fixed, not yet verified): A Drum Kit's macro mappings are lost by Save Kit and Load Kit, and loading another kit leaves the old kit's mappings moving the new pads
- #1777 (Medium - fixed, not yet verified): Locate Missing Samples can keep saying a sample is missing just after the person has copied it into the folder
- #1778 (Medium - fixed, not yet verified): A big sample folder added to Places is listed only in part, and nothing says so
- #1783 (Low - fixed, not yet verified): If accepting a hand-over connection keeps failing, AbleCraft uses a whole processor core until it is closed
- #1852 (Low): Settings can call the Autosaves folder "new" when it is really the usual one that couldn't be opened

## 78. SFZ and SoundFont playback rules (3 Medium)

**Shared fix:** Read the opcodes as the format says.

- #1779 (Medium - fixed, not yet verified): SFZ instruments that put a #define or #include on a line with something else load with parts missing
- #1780 (Medium - fixed, not yet verified): SFZ instruments that balance their layers with `amplitude`, `group_volume`, `master_volume` or `global_volume` play with the wrong levels
- #1781 (Medium - fixed, not yet verified): SoundFont zones that are meant to keep one pitch over several keys, or to cut each other off, load without either and without a note. craft-sf2 ignores scaleTuning and exclusiveClass, so its regions don't carry them; `load_up_to` can't tell, and this comment lists only the filter, LFOs and modulation envelope as left out

## 82. Voices, tails and state in devices (6 Medium, 1 Low)

**Shared fix:** Release and level followers behave as their settings say.

- #1786 (Medium - fixed, not yet verified): In Grain Cloud, reversed grains at Position 0 % play the end of the sample instead of its start
- #1788 (Medium - fixed, not yet verified): Turning up Grain Delay's Frequency from a low value can leave a hole in the delayed sound for up to about a second
- #1790 (Medium - fixed, not yet verified): Switching the Auto Filter back to its Comb type plays a moment of old sound
- #1791 (Medium - fixed, not yet verified): With At the End on Loop, a held Cycle Blend note can click each time its curves come round
- #1792 (Medium - fixed, not yet verified): With every voice in use, a new note cuts the oldest one off dead, which can click
- #1793 (Medium - fixed, not yet verified): Key pressure (polyphonic aftertouch) from a keyboard does nothing on the granular instruments
- #1801 (Low): Resetting the Saturating Limiter leaves a little of the old sound in its Color filters

## 81. Filters, gain and tuning in devices (4 Medium, 1 Low)

**Shared fix:** Account for loop delay and gain.

- #1787 (Medium - fixed, not yet verified): Cycle Blend cuts samples pitched below 50 Hz or above 1 kHz into the wrong cycles, so they play out of tune or garbled
- #1794 (Medium - fixed, not yet verified): At high sample rates the Frequency Shifter no longer shifts bass cleanly: a second copy, shifted the other way, is heard with it
- #1795 (Medium - fixed, not yet verified): High notes on the FM Synth can carry harsh, out-of-tune tones
- #1796 (Medium - fixed, not yet verified): An impulse response recorded at a higher sample rate than the Set can sound harsher than the file
- #1800 (Low): Grain Studio's Loop mode is about 3 dB quieter than Classic at the same settings

## 97. Effects: held sound, tails and stereo (1 Medium)

**Shared fix:** What is held or still ringing is neither changed nor cut short, and both sides are treated alike.

- #1789 (Medium - fixed, not yet verified): Some effects sound different at another sample rate, or when Hi-Quality is switched on, because amounts are fixed in samples

## 98. Musical time in devices and the window kept free (1 Medium)

**Shared fix:** Synced devices take the bar from the transport; long work runs on its own thread.

- #1797 (Medium - fixed, not yet verified): In long bars at a slow tempo, bar-synced times are cut short and fall out of time

## 85. Note, envelope and marker editing (4 Medium, 3 Low)

**Shared fix:** Limit a move once for the whole selection; nothing counts as an edit unless it changed.

- #1798 (Medium - fixed, not yet verified): Generate > Seed can write notes of the same pitch that overlap each other, so the later note may be cut short
- #1799 (Medium - fixed, not yet verified): Generate > Stacks writes wrong chords when the Set's scale does not have seven notes
- #1818 (Low): Double-clicking in the note editor can put a second note of the same pitch on top of one already in that grid step
- #1819 (Medium): Dragging a note's left edge earlier can run it over the note before it on the same pitch
- #1836 (Medium - fixed, not yet verified): Fit to Scale can delete a note you hear because a switched-off note is in its way
- #1843 (Low): Invert can leave two notes stacked on the same pitch and start
- #1844 (Low): Dragging Length down on a very short loop makes the loop longer

## 80. Audio to notes, grooves and tempo lanes (2 Medium)

**Shared fix:** Use the clip as it is heard.

- #1803 (Medium): A piece cut from an Arrangement clip plays its unlinked envelopes from the wrong place once it is pasted into a Session slot
- #1807 (Medium): The tempo in a sample's file name is missed when a dot comes right before the number

## 84. Selection, clipboard and paste (5 Medium)

**Shared fix:** Act on exactly what is picked, in the view on screen.

- #1804 (Medium): A copied clip with a Send envelope can drive the wrong return when it is pasted after a return track was deleted
- #1805 (Medium): A copied track can take its sound from, or send it to, the wrong track when it is pasted after another track was inserted, moved or deleted
- #1806 (Medium): A clip with a 'Jump to N' follow action can jump to the wrong row after scenes are inserted or deleted
- #1808 (Medium): Consolidate joins only one clip when several Arrangement clips were picked with Ctrl+click
- #1809 (Medium): Paste Time can put a take's recording on the wrong take lane after a take lane was deleted

## 65. Renders for freeze, bounce, export and consolidate (1 Medium)

**Shared fix:** A render sounds as the clip or track plays, and says when it fails.

- #1814 (Medium - fixed, not yet verified): After Freeze, Flatten or Bounce Track in Place, a track's Pan knob and Pan automation do nothing in the whole Arrangement if just one of its clips had a Pan envelope

## 92. Clips and views drawn (2 Medium, 1 Low)

**Shared fix:** Draw and scroll only what is on screen, on the same grid as the bars.

- #1821 (Medium): A clip, locator, loop brace or time selection being dragged in the Arrangement can jump to the start of the song when the pointer leaves the window
- #1823 (Medium): A quick drag across a take lane comps from the wrong place: it starts where the pointer had got to when the drag was recognised, not where the mouse went down
- #1848 (Low): The Chorus sweep picture jumps while Rate is turned, and snaps back to its start when the sound stops

## 93. Panels: everything can be reached (3 Medium, 2 Low)

**Shared fix:** A row that does not fit scrolls; the edge or control under the pointer is the one that acts.

- #1835 (Medium - fixed, not yet verified): In the browser's Samples list a file can appear twice, and the Down arrow then sticks on it
- #1839 (Medium - fixed, not yet verified): Samples from added folders show only their bare file name, so files with the same name in different folders can't be told apart
- #1845 (Medium): Removing the folder that is open in the browser leaves its files listed with nothing picked in the sidebar
- #1851 (Low): Samples may make the window slow with big sample folders
- #1853 (Low): Several browser texts still say only WAV files work, though the lists show every audio format AbleCraft reads

## 83. Song model checks and references (1 Low)

**Shared fix:** Range-check what files hold; scale every beat a clip stores.

- #1847 (Low): A new macro variation can get a name that is already in use
