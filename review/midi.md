# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(44).md`](../ISSUES(44).md).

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

### - [x] 1018. With two Sync inputs, Start, Stop, Continue and Song Position from the input that is not followed still work the transport, and its Start hands the tempo over to it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:35 UTC. ClockFollow::follows(port, at) - no port followed yet, the followed port, or the followed one quiet past CLOCK_QUIET on the shared clock; follow_clock lets Start, Continue, Stop and Song Position through only when it says yes. A Start begins following its own port afresh (ClockFollow::start), instead of a reset that let any port's next tick claim the follow
- **To verify:** app::app_tests::the_input_not_followed_leaves_the_transport_alone (port 0 followed at 128; Start, interleaved ticks at 100, Song Position and Stop from port 1: tempo 128, position not sent home, still playing; with the check taken out and Start resetting as before it fails, tempo 100 - tried 2026-12-24); the other clock tests and the full suite pass (1136)

`src/app.rs:6338`: #972/#999 make ClockFollow follow one port and ignore another's ticks while the first runs, but `follow_clock` filters only Clock ticks: Start, Continue, Stop and Song Position from any Sync port act at once (app.rs:6338-6352), and Start calls `clock_follow.reset()` whatever port sent it, so the next tick claims the follow. Example: drum machine A (128 BPM) followed, sequencer B (100 BPM) also on Sync: Start on B jumps to bar 1 and the tempo moves to 100; Stop on B stops playback while A is still followed.

**Fix:** A `ClockFollow::follows(port, at)` check (no port followed, the followed port, or the followed one quiet past CLOCK_QUIET on the shared clock); `follow_clock` ignores Start/Continue/Stop/Position from other ports and resets on Start only from the followed port (or none). Test: port 0 ticks at 128 until followed, Start from port 1, interleaved ticks (port 1 at 100), Stop from port 1: the tempo stays 128, the position isn't reset, playback goes on (today: position 0, tempo 100, stopped).
