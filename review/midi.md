# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(151).md`](../ISSUES(151).md).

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

### - [x] 1230. A MIDI file with an enormous track name can freeze AbleCraft or use up its memory when imported (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 18:52 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:38 UTC. `model::short_name` cuts a name out of a file to 256 characters; the MIDI import uses it before the name is copied for each channel. The Live Set import had the same: its track, clip, scene, locator, chain, pad and device names go through it too.
- **To verify:** `app_tests::a_huge_name_in_a_file_is_cut` imports a MIDI file in both views; `als::tests::huge_names_are_cut`.

`src/midifile.rs:50`: `parse` keeps the name at any length (craft-midi doesn't limit it either) and copies it once per channel used. Import then makes it the track's and the clip's name, and the Session header clones and lays out the whole name every frame. Example: A .mid file holds one track with a 50 MB track-name event and one note on each of 16 channels. The import makes 16 parts, each with its own 50 MB name, which is copied again into the track and the clip. That is over 1.5 GB, and every frame then lays out names of 50 million characters, so the window stops answering.

**Fix:** Cut `t.name` to 256 characters in `parse`, the limit assistants' names already have.
