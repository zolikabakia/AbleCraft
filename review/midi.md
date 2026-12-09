# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 30. Sending MIDI out can stall the audio thread, and its queue has no limit (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-08 01:24 UTC, on top of commit `394002a`. MIDI out goes through a queue of fixed size (`midi_out::QUEUE`, `try_send`): nothing waits or asks for memory on the audio thread, and a stuck port drops messages instead of filling memory. `ext_on` has room for `EXT_ON_MAX` notes made up front.

`src/midi_out.rs:21`: the engine's `send_midi_out` (`src/engine.rs:3754`) calls `tx.send` on an
unbounded `std::sync::mpsc::channel` for every note and controller message. That channel allocates
a new block every few dozen messages, on the audio thread, and `ext_on.push` there can allocate too.
If the port's send blocks (a stuck driver or virtual port), messages pile up until memory runs out.
MIDI input, MIDI files, control-surface and pad decoding showed no panics on bad data.

**Fix:** a fixed-size lock-free ring that drops on overflow, and give `ext_on` its capacity up
front.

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

### - [x] 438. Quitting or turning the audio engine off leaves notes sounding on an external synth (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. `Rt::release_midi_out` sends each note sent out its note-off on its own port and channel, then All Notes Off on every port: at Stop (so when the engine is turned off too) and when AbleCraft closes (with a moment for the MIDI-out thread). Stop is tested (`notes_sent_out_always_end`); quitting is not.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/midi_out.rs:40`: the "all notes off on every port" message (port `usize::MAX`) is handled, but nothing in `src/` sends it, and the open notes in `ext_on` are never released at shutdown. A held chord on a hardware synth keeps droning after AbleCraft quits or the engine is turned off.

**Fix:** send `(usize::MAX, [0;3])` from Stop/Panic, from `toggle_audio_engine` and when the app closes, and wait for the MIDI-out thread to drain it before exiting.

### - [ ] 491. A MIDI output plugged in or out while the outputs open can be opened twice or skipped (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/midi_out.rs:33`: the thread counts the ports, then makes a new `MidiOutput` for each index `k` and takes `ports().get(k)`, so a device plugged in or out while the loop runs shifts the indexes and the port names stop matching the connections. With [A, B, C] counted and a new device plugged in at index 1, A, New and B open and C is dropped, so a track whose MIDI To is C sends nothing; on some backends a port that comes back at a new index is opened twice. The inputs had the same bug (#369).

**Fix:** List the ports once, as `MidiIn::open` already does, and connect each one from that list.

### - [ ] 492. All Notes Off from a keyboard leaves channel 1's notes and earlier notes on a channel held, and cuts other channels' notes (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/midi_in.rs:274`: on channel 1 (`c == 0`) the code ends the notes on channels 2-16 but never channel 1's own, because `note_on` doesn't record notes on index 0; it does so with MPE off too; and `note[c]` keeps only the last note per channel. An ordinary keyboard on channel 1 holding a chord sends CC123: `out.ended` is empty and the notes stay held (and the MIDI In light). A keyboard on channel 3 holds C-E-G and sends CC123: only G ends. A multi-timbral keyboard sends CC123 on channel 1: a note held on channel 5 is cut.

**Fix:** Track every held note per channel (a set, not an Option); on a channel's All Notes Off end that channel's notes, channel 1 included, and the other channels only when MPE is on for that port.
