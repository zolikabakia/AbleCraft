# Try-outs that would prove the remaining fixes

Every finding still waiting in `ISSUES(N).md` is fixed in the code, but a test inside AbleCraft
can't show it: it needs real hardware, another computer, a GitHub event, or a decision from the
person. Each try-out below says what to do and what to report back ("it worked", or what
happened instead). A finding moves to `FIXED.md` once its try-out has passed.

Written 2026-12-17; updated 2026-12-31 (cycle 18: its fixes only a try-out can show added; the newest CraftLibs).

## With a MIDI keyboard (Windows)

| # | Do this | It passes when |
|---|---|---|
| 416 | Plug in a MIDI keyboard, start AbleCraft, play a note. Then Options > Rescan MIDI Inputs and play again. | The keyboard still plays after the rescan. |
| 369 | Start AbleCraft and plug the keyboard in while it is starting (in the first second or two). | The keyboard plays, and a note sounds once, not twice. |
| 491 | With a MIDI output (a synth or a virtual port) plug it in or out while AbleCraft starts. | It shows once in Settings > Link, Tempo & MIDI, and notes reach it. |
| 444 | (Only if a MIDI output is slow to open, for example a Bluetooth one.) Start AbleCraft. | The outputs are listed and work, even if they took a few seconds. |
| 1222 | With a drum machine on MIDI clock from AbleCraft, play a click on beat 1 in both, from bar 1 and from bar 5. | Both sound together; the drum machine isn't a clock tick (about 21 ms at 120 BPM) behind. |
| 1330 | On a MIDI track with MIDI To set to a hardware synth's port, play a chord, hold the sustain pedal and let the keys go; then move the pitch wheel and the mod wheel, and press Stop with the pedal still down. The same through an External Instrument. | The chord rings on with the pedal, the wheels are heard on the synth, and at Stop it is silent. |
| 1059 | With a drum machine on MIDI clock from AbleCraft, record from bar 1 with a 2-bar count-in. | The drum machine starts at bar 1, not with the count-in. |
| 1587 | With many plug-ins installed and a plug-in list saved (AbleCraft started before), start AbleCraft and open a Set that uses one of them, then one whose plug-in was installed since. | The first opens at once; the second shows the plug-in as waiting while "Scanning plug-ins" runs, the window going on, and then plays it. |
| 1590, 1594-1596 | Open a real Live Set that has: a Sampler with layers split by its Sample Selector, a Simpler in Slice mode, a Sampler with several samples that loop back and forth, and a Drum Rack whose Macro 1 moves something on a pad. | Only the layer the selector is on plays; the other three are named in the notice after opening. |
| 1589 | Make a virtual MIDI port (loopMIDI on Windows, IAC on a Mac), let another music program send MIDI clock to it with an audio buffer of 1,024 samples or more, and turn Sync on for that port in AbleCraft. Start the other program, then change its tempo. | AbleCraft starts with it, shows its tempo to about half a BPM within two beats, and follows the change. |
| 1584 | With a drum machine on MIDI clock from AbleCraft and a hardware synth on a track's MIDI To, set another track's Track Delay to -100 ms and play a click on every beat in all of them. | The drum machine, the synth, AbleCraft's own tracks and the metronome sound together. |

## With a sound card

| # | Do this | It passes when |
|---|---|---|
| 21 | Arm an audio track with monitoring on, play the Set for a minute while singing or playing into the input. | No crackles or dropouts that weren't there with the input off. |
| 220 | Record on an audio track, then switch the output device to one at another sample rate (for example 44.1 kHz headphones after a 48 kHz interface) and record again. | The second take plays back at the right speed and pitch. |
| 1052 | Arm an audio track on a USB microphone, unplug it, plug it in again and record. | The take has the microphone's sound without choosing the input again. |
| 1506 | Set a track's Track Delay to -100 ms, arm an audio track, press Play, and while it plays press Record just before a beat and clap on that beat. | The clap is in the take, and plays back on the beat. |
| 1506, 1572 | Put a plug-in with a long latency on one track (a linear-phase EQ or a look-ahead limiter), set another track's Track Delay to -100 ms, turn the metronome on and record handclaps, then a few notes from a MIDI keyboard, to the click. | Both takes play back on the click, as they do in an empty Set. |
| 1750, 1752 | Two MIDI tracks to one hardware synth (one channel), a linear-phase EQ or look-ahead limiter on a third track. Set the first track's Track Delay to -50 ms, then to +50 ms. | Only that track's notes come earlier, then later; the other's stay on the click, and no note hangs. |
| 1755 | A clip with a bent note to a hardware synth; while the bend is held, switch the track's MIDI To to another port, then play the first synth by hand. | The first synth plays in tune, with its own bend range. |
| 1758 | Sync to a drum machine or another program's MIDI clock at 20 to 25 BPM. | AbleCraft's tempo follows it. |
| 1053 | With the output on the system default, play and make other headphones the default in Windows. | The sound moves to them within a few seconds. |

## With a hosted plug-in (VST3 or CLAP)

| # | Do this | It passes when |
|---|---|---|
| 603 | Load a plug-in and open its own window. Pop out the Console (View > Console > Pop Out) and type in its Find box. | Typing in the Console plays no notes. |
| 727 | On a Mac and on Linux, load a plug-in whose own window draws with OpenGL (Surge XT, Vital), open its window and close it again, a few times. | AbleCraft's window keeps drawing; it never goes black. |
| 183 | Save a Set with a VST3 plug-in, open it in the window, make the window fail (for example a failing graphics driver), or check the exit after a window error. | The command prompt shows the program ended (no hang), and an error, if any, is in the log. |
| 1046 | Load a VST3 synth, pick a patch in its own window, and without saving press Freeze, then Unfreeze; then Export Audio. | Both renders play the chosen patch, and Unfreeze brings it back. |
| 1085 | Turn the computer MIDI keyboard on, open a synth plug-in's own window, and press Ctrl+S and Ctrl+A in it; then play a few letter keys. | The shortcuts play no note; the letter keys alone still do. |
| 1523 | On an AZERTY or QWERTZ keyboard (or with that layout chosen in Windows), turn the computer MIDI keyboard on, open a synth plug-in's own window and play the two letter rows. | Each key plays the note it plays with AbleCraft's own window in front. |
| 1565 | On a computer where AbleCraft never ran: `ablecraft --export mix.wav SET` of a Set with an installed plug-in. | It scans first, then exports with the plug-in heard; it doesn't say "not installed". |
| 1736 | Put a CLAP plug-in with look-ahead (a limiter such as LSP's or ZL's) on a drum track, beside a copy of that track without it. Play, and switch its look-ahead on and off, in its own window and with its control in AbleCraft. Save the Set, open it again and play. Then export both tracks together. | Both tracks stay exactly together each time (one drum, no flam), after a short gap at the switch at most; so they do right after opening the Set and in the exported file. A CLAP synth held on a chord while its latency changes sounds on. |
| 1893, 1894 | With that limiter's look-ahead automated to change in the middle of the song, Export with "Main mix and each track". Then play a CLAP synth with the sustain pedal and the mod wheel, send Reset All Controllers (many keyboards' panic button) and let the synth restart (a change of its quality or latency setting). | In every file the limited track stays together with the others to the end. After the restart no note hangs and nothing is bent. |
| 1898 | Put a synth plug-in (VST3 or CLAP) on a track, pick a sound in its window and save the Set. Pick another sound, leave its window open, and open the same file again with File > Open. Then the same through an assistant (`open_set`), and Ctrl+Z. | The sound saved in the file plays and shows each time, and the window of the one before is closed; after Ctrl+Z the other sound is back. |
| 1900 | Use hosted plug-ins as always, one whose look-ahead or outputs can be changed among them, and change those while the Set plays. | No notice says that a plug-in "didn't start with its settings". If one does, it names the right plug-in and track, and the plug-in plays again after a change of one of its controls or, where that doesn't do (some VST3 plug-ins - #1920), once it is taken out and put in again. |
| 1904 | On a Mac: look at the browser's empty search field, Settings > MCP, Help > Keyboard Shortcuts down to "Other keys", and point at an Arrangement lane with the Info View open. | They name the Mac's keys (⌘F, ⌘Z, ⌘ with the arrows and the wheel), and those keys do what is said. |
| 1906, 1907 | With a screen reader on (Narrator, VoiceOver or Orca), go through the browser's list, the mixer and the Arrangement's track headers. | A row says which of how many it is; Solo, Arm, Volume, Pan, the sends and the choosers say their track. |

## On a Mac (Apple silicon or Intel)

| # | Do this | It passes when |
|---|---|---|
| 12 | Record an audio track from the Mac's microphone (allow microphone access when asked). | The take has sound. |
| 305 | Load a third-party VST3 or CLAP plug-in. | It loads and makes sound. |
| 1858 | Open the downloaded app on the oldest macOS at hand (11 is the oldest it says it runs on). With Xcode's tools: `otool -l AbleCraft.app/Contents/MacOS/ablecraft`, and look for `minos`. | It starts and plays; `minos` is 11.0. On an older system macOS says that the app needs a newer one. |
| 428 | Double-click a `.ablecraft` file (and a `.als` file) in Finder. | AbleCraft opens it. |
| 567 | Copy the downloaded app to another Mac (or another user) and open it. | It opens after "Open Anyway", not "damaged". |
| 733 | Load a plug-in that generates code as it runs (a scripting synth, for example). | It loads and makes sound; AbleCraft doesn't crash. |
| 727 | Open and close a plug-in's own window (one that draws with OpenGL) a few times. | AbleCraft's window keeps drawing, never black. (Also on Linux.) |
| 700 | Start AbleCraft from Terminal with `ABLECRAFT_MULTI=1 /Applications/AbleCraft.app/Contents/MacOS/ablecraft`, then double-click a .ablecraft Set in Finder. | The Set opens in that window (before, nothing happened). |

## With the Windows installer

| # | Do this | It passes when |
|---|---|---|
| 559 | Install for all users, then run a newer setup. | It offers to update the existing install, and there is one AbleCraft afterwards, not two. |
| 760 | As a standard user, install for all users (approving with a separate admin account), use AbleCraft once, then uninstall the same way. | No offer to delete settings; a note says each user's settings stay in their own %APPDATA%\AbleCraft, and the user's settings are still there. |
| 563 | Install a release, then run the setup of an older one. | It says the installed one is newer, and asks before replacing it. |
| 558 | (Only when a pre-release, such as 0.3.200-beta, is built.) | The setup is made and installs. |
| 342 | Run a newer setup over an earlier install. | It asks to update and installs into the same folder as before. |
| 1184 | Save a script and a default Set (Settings), then uninstall and say Yes to removing the settings, User Library and autosaves. | `Scripts` and `Default.ablecraft` are still in the app's data folder. |
| 1305 | Write a few lines in the Script window, close AbleCraft without saving them, then uninstall and say Yes to removing the settings. | `script-draft.luau` is still in the app's data folder; after installing again the lines are back in the editor. |
| 1086 | In a command window, start `ablecraft-cli --stress report.md` and press Ctrl+C. | No `ablecraft.exe` is left in Task Manager. |
| 1187 | Install, then run a newer setup and choose another folder. | The copy in the old folder is gone, and one AbleCraft is listed under installed apps. |
| 1307 | Install, start `ablecraft-cli --mcp-stdio` from that folder in a command window, then run a newer setup and choose another folder. | The setup asks to close it, or says at the end which of the old programs is still there. |
| 1308 | Install with both boxes ticked, then run a newer setup, choose another folder and untick both. | Double-clicking a Set and the desktop shortcut both open the new copy; uninstalling takes both away. |
| 1866 | Install with "Open .ablecraft Sets with AbleCraft" and the desktop shortcut ticked. Run a newer setup into the same folder and untick both. Then run it once more with both ticked. | After the second setup a double-clicked Set no longer opens with AbleCraft and the shortcut is gone; after the third both are back. |
| 1916 | Install with the desktop shortcut left unticked, then copy the Start menu's AbleCraft shortcut to the desktop. Run a newer setup into the same folder with the box still unticked. Then the row above (#1866) once more. | The copied shortcut is still there and starts AbleCraft; one the setup made itself goes when its box is unticked. |
| 1188 | Uninstall while AbleCraft is open. | It asks you to close AbleCraft first, and nothing is removed until it is closed. |

## In the popped-out windows

| # | Do this | It passes when |
|---|---|---|
| 1170 | Pop out the Script window, copy some text elsewhere, click in the editor and press Ctrl+V; then select it and press Ctrl+C and Ctrl+X. | The text goes in, is copied, and is cut. |

## With real files of the original's

The tests are made of text in the two ways its files are believed to keep these things; a real file
shows which it is.

| # | Do this | It passes when |
|---|---|---|
| 1344 | Open a Live Set whose instrument rack has a key split and velocity layers. | Each chain plays on its own keys and velocities, as in Live. |
| 1345 | Drag a rack preset (`.adg`) with two or more chains onto a track. | The rack has every chain, with its devices and level. |
| 1346 | Drag a drum rack preset with a Simpler loaded from a preset, and a pad with only a synth. | Each pad has its own sample; the synth's pad is empty, and no `.adv` is said to be missing. |
| 1347 | Open a Live Set with a Sampler that has many samples (a piano, say). | Every key plays its own sample, the loops hold without a click, and quiet and loud notes differ. |
| 1348 | Open a Live Set, and drag a drum rack preset, with pads turned down, panned, muted and in a choke group. | The pads have those levels, pans, mutes and choke groups. |
| 1358 | Drag a single device's preset (`.adv`), an effect and an instrument, onto a track. | The device comes in with its settings; one AbleCraft has no version of is named. |
| 1527-1529, 1534 | Open a real Live Set that has: a clip warped at a very low or high tempo (below 20 or over 999 BPM), a Delay with one side synced and the other in ms, a rack whose Macro 9 to 16 moves something, and a Sampler with several samples that loop a single cycle. Compare each with Live. | Each sounds as in Live; the Delay's and the macros' changes are named in the notice after opening. |
| 1770 | Open a Live Set with a drum rack whose pads' Simplers have their own Volume and Pan. | Each pad is as loud, and sits where, as in Live; a volume envelope or a filter on one is named in the notice. |
| 1771-1775 | Open a real Live Set that has: a clip with a follow action, one with a Velocity Amount at launch, one with a groove, a track on a side of the crossfader, a Drum Rack with a return chain, a pad with Drum Sampler, a curved automation line, and automation of a control AbleCraft hasn't. (The names of these in the file are what they are believed to be.) | The notice after opening names each of them, with how many, and nothing the Set doesn't have. |
| 1530 | Send a real Live Set with one unwarped audio clip that has a Volume envelope drawn from 0 to 4 seconds. (Nothing is changed for this one: the file settles whether those times are seconds or beats.) | The `Time` values of the clip's envelope are read: 4 means seconds, 8 (at 120 BPM) beats. |
| 1531 | Send an old Live Set or preset (Live 9 or 10) whose sample lies outside its own folder. (Nothing is changed for this one either.) | Its `RelativePathElement` lines show how "one folder up" is written. |

## With AbleCraft behind another window (Windows)

| # | Do this | It passes when |
|---|---|---|
| 1356 | Start AbleCraft, put an Explorer window over it and double-click a Set there. | AbleCraft comes to the front with the Set; its taskbar button doesn't just flash. |

## On Linux

| # | Do this | It passes when |
|---|---|---|
| 1335 | Choose a sound card output that offers 24-bit but no 32-bit or float format (`aplay --dump-hw-params -D hw:N /dev/zero` lists them), then record from its input. | It plays and records, with no "unsupported sample format". |
| 1334 | With an output that runs at 44.1 kHz only, record a stereo input whose own rate is 48 kHz. | The take's left and right are different, as played. |
| 609 | Install with `sh install.sh`, then double-click a `.ablecraft` file in the file manager. | AbleCraft opens it. |
| 1867 | Make the AppImage in WSL from a Windows checkout (`sh build-linux.sh`, `sh tools/package-appimage.sh`), then `desktop-file-validate` on the `ablecraft.desktop` in it. | It says nothing. |
| 506 | Start AbleCraft, then open a Set by double-clicking while it runs, with the disk full or the hand-over folder read-only. | The running copy keeps working; the second launch says it couldn't hand the Set over. |
| 1514 | With a hardware synth connected, Settings > Rescan MIDI Inputs, then play a MIDI track whose MIDI To is that synth. | No "AbleCraft:..." port is listed, and each note plays once. |
| 1522 | Tick a MIDI controller as a control surface, quit, plug another USB MIDI device in, start again. | The controller is still ticked and works. |

## On GitHub (needs the person's go-ahead)

| # | Do this | It passes when |
|---|---|---|
| 634 | Re-run an older Build run on main from the Actions page. This publishes one extra release of an older version. | That release is not marked Latest; the newest one stays Latest. |
| 565, 434 | Delete one of the old branches (for example `fix/engine-569-576`) while a Review run of another branch is going. | The other branch's Review run is not cancelled. |
| 308 | Happens by itself once there are more than 30 fix-list issues. | No second "fix list (main)" issue appears. |
| 430 | Two pushes to main a few minutes apart, while the first one's release is uploading. | The first release has all its files. |
| 1185 | While the newest commit's release job waits, re-run an older Build run on main. | The newest commit still gets its release, marked Latest. |
| 1422 | On Linux, choose an output that opens as 24-bit (as for #1335) and turn a track up until Main goes well over 0 dB. | It distorts as on any other card; no loud cracks on top. |
| 1432-1434, 1436-1439 | Open a real Live Set that has: a loop warped with a few markers of your own, a clip with its Volume envelope drawn flat, a Simpler that is cropped, looped and transposed, a drum rack with two chains on one pad, scenes with a tempo and a time signature of their own, a time signature change in the Arrangement, and a Delay synced to different note lengths left and right. Compare each with Live. | Each sounds and shows as in Live; what AbleCraft can't do is named in the notice after opening. |
| 1398, 1399 | On GitHub: open a Build run that failed to compile and look at its Summary. Then look at a green run after GitHub updated its runner image. | The failed run's Summary lists each compiler error as an annotation. After an image update the "vendor-cache" step says no cache was found and makes a new one, once. |
| 1310 | Push to a branch and delete it on GitHub while its Review run is still going. | Its "fix list" issue stays closed. |
| 15 | Happens by itself if a build ever fails before compiling (for example a download fails). | The error shown is the real one, not "No such file". |

## Menus and names of controls (fixed on 2027-01-01)

| # | Do this | It passes when |
|---|---|---|
| 1644 | On a Mac: open File, Edit, View and Options in the system's menu bar with an empty Set, then again after an edit, with the Browser closed and in the Arrangement View. Then press Cmd+Z and Cmd+X with no menu open. | What can't be done is grey (Close Window, Undo before the first edit), what is open or on has a tick, Undo reads as in the in-window menu, and the shortcuts work whatever was grey when a menu was last open. |
| 1854 | On a Mac: turn the Info View on (?) and rest on Loop, MIDI Map and the launch quantization in the control bar; open the quantization's list and a page of Help > Lessons. | Every key is named with ⌘, ⌥ and ⇧, none as Ctrl or Alt, and the keys named work. |
| 1646 | With a screen reader on (Narrator, NVDA, VoiceOver or Orca): move over the Drum Synth's pads, a kit's pads and chains, a rack, the clip panel's section buttons, the scenes and the track headers. | Each is read by the name it shows (Kick, Snare, a chain's or a track's name), none only as "Pad", "Chain" or "Tab". |

## The newest CraftLibs (moved to on 2026-12-31)

Tests and pictures show the same as before on Windows and Linux; these need real hardware or
another system. "CL" is no finding number: these rows go once they have been tried.

| # | Do this | It passes when |
|---|---|---|
| CL 1 | On Windows with two screens at different scaling (say 100 % and 150 %): drag the window across, then open Settings, a menu and a device's right-click menu on each. | Text and buttons keep their size, and menus and dialogs open beside what was clicked, without black corners. |
| CL 2 | On a German, French or similar keyboard on Windows: type @, [ and { with AltGr in a track name, then press AltGr with a letter with no field open. | The characters are typed; outside a field AltGr acts as Ctrl+Alt and plays no note. |
| CL 3 | On a laptop trackpad or a Magic Mouse: flick the Arrangement and press Ctrl (Cmd on a Mac), Alt or Shift while it still coasts. | It goes on scrolling; it does not start to zoom or change direction. |
| CL 4 | Open a CLAP and a VST3 plug-in's own window, move and close it, and type in one of its fields. | It behaves as before, and AbleCraft's shortcuts work again once its window is closed. |
| CL 5 | On a Mac: the menu bar, Cmd shortcuts, the red, yellow and green window buttons, Open and Save, and a Set double-clicked in Finder. | All work as before. |
| CL 6 | On Linux, once under Wayland and once under X11: move and resize the window, copy and paste text, open a Set, and pull the Mixer out into a window of its own. | All work as before. |
| CL 7 | Type a track name in Korean, Japanese or Chinese, and take back the last character while it is still being composed. | Only that character goes; the name's other text stays. |

## Can only be read, not shown

These fixes change how fast something runs or where a value comes from, with no difference a
test or a try-out could see; they stay listed until a review reads them: #6 (tokens from the
system's random source), #394 (lookups made faster; #338 is fixed only in part, see #699), #253 (spectral effects' input
window), #244 (NaN in an impulse response, already caught by the vendored filters), #424 (the
pad name is the same either way today), #531 (one pointer can't do both in one frame), #560's
"no answer" path.

Still open, needing certificates (a cost decision for the person): #16 (Windows code signing),
#103 (macOS notarization). #329 is a note about process, not code.
