# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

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

### - [x] 1514. On Linux, Rescan MIDI Inputs makes AbleCraft hear its own MIDI output, so notes sent to a synth come back in and play again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. AbleCraft's own ports are left out of both lists by their names, which the code that opens them shares
- **To verify:** `midi_in::tests::ports_are_named_the_same_each_time`; the ports themselves: docs/TRY-OUTS.md

`src/midi_in.rs:41`: `list_ports` returns every ALSA sequencer port, and midir creates a readable, subscribable port ("AbleCraft:ablecraft-out") for each output connection. After a rescan these are opened as inputs, and at start AbleCraft's own "ablecraft-in" ports are opened as MIDI outputs. Example: On Linux with a hardware synth connected, click Settings > Rescan MIDI Inputs, then play a MIDI track whose MIDI To is that synth. Each sent note also arrives on the new "AbleCraft:ablecraft-out" input and plays the armed or selected MIDI track. If that track itself sends to the synth, each note is sent out again in a loop.

**Fix:** Leave out ports whose client is AbleCraft's own (by client id, or by the "AbleCraft:ablecraft-in" / "AbleCraft:ablecraft-out" names) in both lists.

### - [x] 1522. On Linux, MIDI port settings can be forgotten when a device is plugged in again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. The numbers at the end of a Linux port's name are cut off where the ports are listed, two alike get a counter, and names kept before (settings, and a track's MIDI To in a Set, frozen tracks' originals too) are read the same way
- **To verify:** `midi_in::tests::ports_are_named_the_same_each_time`, `prefs::tests::midi_ports_kept_with_their_numbers_are_found_again`; the ports themselves: docs/TRY-OUTS.md

`src/midi_in.rs:41`: `list_ports` keeps midir's ALSA name, which ends in the client and port numbers ("X-Touch:X-Touch MIDI 1 28:0"), and Settings saves that whole name for ports switched off, Sync, control surfaces, pad grids, MIDI clock out and MPE. Example: A Mackie controller is ticked as a control surface while it is ALSA client 28. After a restart with another USB MIDI device plugged in first, it is client 32. Its saved name matches nothing, so its faders and buttons play notes and controllers on the selected track until it is ticked again.

**Fix:** Cut the trailing "client:port" from the saved name, adding a counter only when two ports share a name, and match older saved names without it.

### - [x] 1523. On a keyboard that isn't QWERTY, the computer MIDI keyboard plays other notes while a plug-in's window is in front than it does in AbleCraft's own window (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 08:20 UTC, commit `486c0b95` (Cycle 18 medium review)
- **Fixed:** 2026-12-31 10:27 UTC. A note key is asked for by where it sits: its scan code through the keyboard's own layout (`MapVirtualKeyW`)
- **To verify:** `plugkeys::tests::note_keys_go_by_where_they_sit`; a real AZERTY or QWERTZ keyboard: docs/TRY-OUTS.md

`src/plugkeys.rs:113`: `virtual_key` asks Windows for the key that types the letter, while `handle_keys` goes by where the key sits (`physical_key`), as #548 settled. Example: On an AZERTY keyboard with the computer MIDI keyboard on, the key left of S (it types Q) plays C in AbleCraft. With a synth's editor in front that key plays nothing, and the key above it (it types A) plays C instead. On QWERTZ the G# key between T and U stops playing.

**Fix:** Turn each note key's scan code into a virtual key with `MapVirtualKeyW` before asking `GetAsyncKeyState`.
