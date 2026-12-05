# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 30. Sending MIDI out can stall the audio thread, and its queue has no limit (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/midi_out.rs:21`: the engine's `send_midi_out` (`src/engine.rs:3754`) calls `tx.send` on an
unbounded `std::sync::mpsc::channel` for every note and controller message. That channel allocates
a new block every few dozen messages, on the audio thread, and `ext_on.push` there can allocate too.
If the port's send blocks (a stuck driver or virtual port), messages pile up until memory runs out.
MIDI input, MIDI files, control-surface and pad decoding showed no panics on bad data.

**Fix:** a fixed-size lock-free ring that drops on overflow, and give `ext_on` its capacity up
front.

### - [ ] 360. With EXT sync on, an external MIDI Start, Stop or Continue waits for the next redraw (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/midi_in.rs:47`: the input callback wakes the window only for messages below 0xF0, which leaves out Start (0xFA), Continue (0xFB), Stop (0xFC) and Song Position (0xF2), not just the clock ticks the comment means. With EXT on and nothing moving on screen, a drum machine's Start waits in the channel and the transport starts only when the person moves the mouse, seconds late; a Stop from the master does not stop AbleCraft until the next repaint either.

**Fix:** skip the wake only for 0xF8 (clock); wake for 0xFA, 0xFB, 0xFC and 0xF2.

### - [ ] 369. A MIDI port plugged in while the inputs open can be opened twice or skipped (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/midi_in.rs:36`: `open()` counts the ports with one `MidiInput`, then makes a new `MidiInput` per index and looks up `ports().get(k)` again, so the list can change in between. A USB keyboard plugged in during start-up or a rescan shifts the indices: one controller's notes arrive twice on two port numbers and another is never opened.

**Fix:** list the ports once and connect each port from that list, using a fresh `MidiInput` only to connect.

### - [ ] 416. On Windows, Rescan MIDI Inputs drops every keyboard that was already connected (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)

`src/dialogs.rs:480`: `self.midi_in = Some(MidiIn::open())` opens the ports while the old `MidiIn` still holds them (it is dropped only after the new one is built); WinMM inputs open only once, so `connect` fails and each one is skipped. Plugging in a second controller and rescanning loses the first until restart, and the page can say 'No MIDI input found'. The rescan also ignores ABLECRAFT_NO_MIDI.

**Fix:** set `self.midi_in = None` before opening again, and honour ABLECRAFT_NO_MIDI as startup does (`src/app.rs:768`).

### - [x] 438. Quitting or turning the audio engine off leaves notes sounding on an external synth (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. `Rt::release_midi_out` sends each note sent out its note-off on its own port and channel, then All Notes Off on every port: at Stop (so when the engine is turned off too) and when AbleCraft closes (with a moment for the MIDI-out thread). Stop is tested (`notes_sent_out_always_end`); quitting is not.

`src/midi_out.rs:40`: the "all notes off on every port" message (port `usize::MAX`) is handled, but nothing in `src/` sends it, and the open notes in `ext_on` are never released at shutdown. A held chord on a hardware synth keeps droning after AbleCraft quits or the engine is turned off.

**Fix:** send `(usize::MAX, [0;3])` from Stop/Panic, from `toggle_audio_engine` and when the app closes, and wait for the MIDI-out thread to drain it before exiting.

### - [ ] 444. If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)

`src/midi_out.rs:52`: `recv_timeout(3s)` gives up and the names sent later are lost, so `out_ports` stays empty while the thread still holds the ports (exclusively on Windows); start-up also blocks the window for up to 3 s. A slow virtual driver leaves MIDI To empty and surface feedback silent.

**Fix:** keep the receiver and pick up the names later in the UI loop, or let the thread report them asynchronously.
