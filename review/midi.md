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

### - [x] 438. Quitting or turning the audio engine off leaves notes sounding on an external synth (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. `Rt::release_midi_out` sends each note sent out its note-off on its own port and channel, then All Notes Off on every port: at Stop (so when the engine is turned off too) and when AbleCraft closes (with a moment for the MIDI-out thread). Stop is tested (`notes_sent_out_always_end`); quitting is not.

`src/midi_out.rs:40`: the "all notes off on every port" message (port `usize::MAX`) is handled, but nothing in `src/` sends it, and the open notes in `ext_on` are never released at shutdown. A held chord on a hardware synth keeps droning after AbleCraft quits or the engine is turned off.

**Fix:** send `(usize::MAX, [0;3])` from Stop/Panic, from `toggle_audio_engine` and when the app closes, and wait for the MIDI-out thread to drain it before exiting.

### - [x] 444. If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 22:28 UTC, on top of commit `20a6dd8`. The outputs wait at most 0.3 s at start; when slower, their names come later (`MidiOut::later`, picked up in `handle_midi`) and go to the engine and clock ports then.

`src/midi_out.rs:52`: `recv_timeout(3s)` gives up and the names sent later are lost, so `out_ports` stays empty while the thread still holds the ports (exclusively on Windows); start-up also blocks the window for up to 3 s. A slow virtual driver leaves MIDI To empty and surface feedback silent.

**Fix:** keep the receiver and pick up the names later in the UI loop, or let the thread report them asynchronously.

### - [ ] 459. Every Stop sends Sustain Off and All Notes Off to every MIDI output port (Medium)

- **Status:** Open
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)

`src/engine.rs:2565`: `Rt::stop` calls `release_midi_out`, which always sends `(usize::MAX, ..)`, and the MIDI-out thread turns that into `panic_messages()` on every connection, all 16 channels. A hardware synth played by hand, or by other software through a virtual port, loses its sustain pedal and notes at every Stop in AbleCraft, though no track sends to it.

**Fix:** at Stop, send only the note-offs for the notes in `ext_on`; keep the all-ports panic for turning the engine off and quitting, or limit it to the ports and channels tracks used.

### - [ ] 460. Reopening the output at another sample rate leaves notes hanging on an external synth (Medium)

- **Status:** Open
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)
- **Re-checked:** 2026-12-06 01:08 UTC, still present (second pass over the fix rounds)

`src/engine.rs:5383`: the rebuild keeps `midi_out`, `out_ports` and `chase` (#205), but `*rt = Rt::new(..)` drops the old `TrackRt`s with their `ext_on` lists without sending note-offs, so a note held on a hardware synth when the output changes rate drones until Panic or quit.

**Fix:** call `rt.release_midi_out()` before `Rt::new`, while the old tracks still hold `ext_on`.

### - [ ] 470. After the output changes sample rate, MIDI clock out stops (Medium)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/engine.rs:5383`: the rebuild keeps `midi_out`, `out_ports` and `chase` (#205) but not `clock_ports`, which only `apply_clock_ports` sets at start or on a change, so `send_clock` returns early and a drum machine synced to AbleCraft stops following after a switch from 44.1 to 48 kHz. The hanging notes from the same rebuild are #460.

**Fix:** carry `clock_ports` across the rebuild.
