# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

### - [x] 369. A MIDI port plugged in while the inputs open can be opened twice or skipped (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 22:28 UTC, on top of commit `20a6dd8`. The input ports are listed once and each is connected from that list (midir finds a listed port again by its identity), so a port plugged in meanwhile can't shift the numbers.

`src/midi_in.rs:36`: `open()` counts the ports with one `MidiInput`, then makes a new `MidiInput` per index and looks up `ports().get(k)` again, so the list can change in between. A USB keyboard plugged in during start-up or a rescan shifts the indices: one controller's notes arrive twice on two port numbers and another is never opened.

**Fix:** list the ports once and connect each port from that list, using a fresh `MidiInput` only to connect.

### - [x] 416. On Windows, Rescan MIDI Inputs drops every keyboard that was already connected (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-05 22:28 UTC, on top of commit `20a6dd8`. Rescan MIDI Inputs closes the old inputs before opening them again and honours `ABLECRAFT_NO_MIDI` (`MidiIn::reopen`).

`src/dialogs.rs:480`: `self.midi_in = Some(MidiIn::open())` opens the ports while the old `MidiIn` still holds them (it is dropped only after the new one is built); WinMM inputs open only once, so `connect` fails and each one is skipped. Plugging in a second controller and rescanning loses the first until restart, and the page can say 'No MIDI input found'. The rescan also ignores ABLECRAFT_NO_MIDI.

**Fix:** set `self.midi_in = None` before opening again, and honour ABLECRAFT_NO_MIDI as startup does (`src/app.rs:768`).

### - [x] 444. If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 22:28 UTC, on top of commit `20a6dd8`. The outputs wait at most 0.3 s at start; when slower, their names come later (`MidiOut::later`, picked up in `handle_midi`) and go to the engine and clock ports then.

`src/midi_out.rs:52`: `recv_timeout(3s)` gives up and the names sent later are lost, so `out_ports` stays empty while the thread still holds the ports (exclusively on Windows); start-up also blocks the window for up to 3 s. A slow virtual driver leaves MIDI To empty and surface feedback silent.

**Fix:** keep the receiver and pick up the names later in the UI loop, or let the thread report them asynchronously.

### - [x] 491. A MIDI output plugged in or out while the outputs open can be opened twice or skipped (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)
- **Fixed:** 2026-12-09 14:20 UTC, on top of commit `289c039`. The MIDI outputs are listed once and each is connected from that list, as the inputs are, so a device plugged in or out meanwhile can't shift which port is opened.

`src/midi_out.rs:33`: the thread counts the ports, then makes a new `MidiOutput` for each index `k` and takes `ports().get(k)`, so a device plugged in or out while the loop runs shifts the indexes and the port names stop matching the connections. With [A, B, C] counted and a new device plugged in at index 1, A, New and B open and C is dropped, so a track whose MIDI To is C sends nothing; on some backends a port that comes back at a new index is opened twice. The inputs had the same bug (#369).

**Fix:** List the ports once, as `MidiIn::open` already does, and connect each one from that list.

### - [x] 1081. A Mackie Control's Rec button can arm a frozen track or a group, which the on-screen buttons and the Arm shortcut don't allow (#616 and #672 don't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The fix works (a temporary test through `surface_act` failed without it), but the test does not prove the Mackie Rec button of the finding: src/app.rs:9112 looks for the text of the line in app.rs, which also holds the test, so it passes with the check taken out, as does the whole suite. To fix: call `app.surface_act(Act::Arm(0))` on a frozen track and check that it stays disarmed. The mapped control, the assistants and `Song::fix` are proven.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `Track::can_arm` is the one rule for every way to arm (surface strip, mapped control, shortcut, buttons, assistants), and `Song::fix` disarms what can't be armed. #616 and #672 had covered only the on-screen buttons and the shortcut. 2026-12-30 16:56 UTC: The test presses the surface's Rec button (`surface_act`) instead of reading the source.
- **To verify:** `app::app_tests::a_frozen_track_is_never_armed`

`src/app.rs:6506`: `Act::Arm` flips `arm` without checking, and so does a mapped Arm control in `run_mapping_in` (line 6352). Such a track then counts as armed, although nothing can be recorded on it and its strip shows no Arm button to undo it. Example: The person presses Rec on the surface strip of a frozen MIDI track, then selects another, unarmed MIDI track and records. `live_targets` now returns only the frozen track, so the keyboard doesn't play the selected one, and `record_note` skips the frozen track because its clips are locked. The performance is not recorded, and no message says so.

Also found by the review of part 6a (`src/app.rs:6352`): A mapped key or MIDI button, or a control surface's Arm button, can arm a frozen or group track, which the on-screen Arm buttons and the shortcut refuse. `MapTarget::Arm` here and `Act::Arm` (line 6506) toggle `arm` with no `is_group` or `frozen` check. Fix: use the same check as the Arm shortcut in src/actions.rs in both places. Example: Map a key to a track's Arm button, freeze the track, press the key and record. The frozen track is armed with no button to show it, and its take is lost.

**Fix:** Put the check from `arm_selected` in one shared function and use it in all three places.
