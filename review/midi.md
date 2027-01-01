# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(200).md`](../ISSUES(200).md).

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

### - [x] 1584. Hardware following MIDI clock, and synths played through MIDI To, run ahead of the music by Delay Compensation's whole wait (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2026-12-31 23:38 UTC. What goes to hardware waits with the music: `Out` (src/engine.rs) holds each message back for `pdc.total` frames (less the track's own lead for MIDI To), in room made up front. At Stop, and when the ports change, what still waits is settled at once: notes that haven't begun don't, note-offs and the pedal go out, one Stop and no tick after it. A message never overtakes an earlier one on its channel. The External Instrument is sent its notes at once, as its return is lined up already
- **To verify:** `engine::wait_tests::hardware_waits_with_the_music` (past a loop's end, a move, a tempo change, Stop and Play), `engine::wait_tests::what_waits_for_the_music_has_its_room`; with real gear: docs/TRY-OUTS.md

`src/engine.rs:4313`: `send_clock` and `send_midi_out` send at the transport's place, while the tracks, the returns and the click all wait `pdc.total` first. Since a negative Track Delay is now part of that total (#1505), the lead can be up to half a second. Example: A drum machine follows AbleCraft's clock and is heard through the same speakers. One track is set to -100 ms Track Delay. Every AbleCraft track and the metronome now sound 100 ms later, but Start and the clock ticks still go out at once, so the drum machine plays 100 ms ahead of everything.

**Fix:** Hold back clock, Start, Song Position and external notes by `pdc.total`. Leave out External Instrument, whose return is already counted as latency.

### - [x] 1589. AbleCraft may never follow the tempo of MIDI clock that arrives in bunches, as it can from another program over a virtual MIDI port (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `ClockFollow` (`midi_in.rs`) starts its count again only at a gap of over 125 ms or a stamp that goes back: ticks closer together than 2 ms come in a bunch and count. The tempo is the line that fits all the stamps best, and bunched ticks need two beats of them before the first tempo. A steady clock follows after one beat, as before.
- **To verify:** `app::outside_tests::a_clock_in_bunches_is_followed` (through `App::follow_clock`, as MIDI input gives it; 93 to 174 BPM, buffers of 1,024 to 4,096 samples, a steady clock, and a pause), and the row in docs/TRY-OUTS.md

`src/midi_in.rs:208`: `ClockFollow::tick` throws away every collected tick when two come less than 2 ms apart, so it never gathers the 25 it needs. Example: A program sends clock at 140 BPM once per 1024-sample audio buffer at 44.1 kHz (23 ms). Ticks are 17.9 ms apart, so some buffers hold two ticks with nearly the same time stamp. Each such pair clears the history, the count never reaches 25, and the Set's tempo stays where it was.

**Fix:** Clear only on a long gap or a time that goes backwards, keep short gaps, and average over the whole span (guarding against a zero span).

### - [x] 1682. Importing a damaged or cut-off MIDI file, or one past the reader's event limit, says it was imported and doesn't mention that part of it is missing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `MidiFile::missing` holds what the reader says it could not read, and Import MIDI File and a dropped file add "Part of the file is missing: ..." to their message; a file with nothing left to read says so too.
- **To verify:** `app::outside_tests::a_midi_import_says_what_it_leaves_out`

`src/midifile.rs:40`: `parse` only writes the reader's warnings to the log and drops its over-limit flag, so the import message can't pass them on. Example: A .mid file whose download stopped half way is imported. The lenient reader keeps the notes before the cut and warns that a track is shorter than its length says. The person reads "Imported 4 parts from song" and finds out only later that the second half of the song isn't there.

**Fix:** Return the warnings with the file and add the first one to the "Imported ..." message.

### - [x] 1683. Import MIDI File never mentions a file's time signature when it differs from the Set's, although it does mention a different tempo (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. The import's message names the file's time signature beside its tempo where the Set's is another. The Set's own isn't changed, as with the tempo.
- **To verify:** `app::outside_tests::a_midi_import_says_what_it_leaves_out`

`src/midifile.rs:46`: `parse` reads the signature into `sig`, but the import in `src/editops.rs` uses only the tempo. Example: A 3/4 waltz is imported into a new 4/4 Set. The message gives the file's tempo but says nothing of 3/4, so the notes run across the wrong bar lines and the person isn't told why.

**Fix:** Name the file's signature in the import message beside its tempo, or offer to use it.

### - [x] 1692. A clip exported with Export MIDI Clip carries no time signature, so other programs open a 3/4 or 7/8 clip as 4/4 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `midifile::write` is given the time signature: the clip's own, else the Set's at the place of the clip in the Arrangement. `export_midi` has no other caller.
- **To verify:** `app::outside_tests::an_exported_midi_clip_has_its_time_signature` (the menu command through its file dialog)

`src/midifile.rs:85`: The export leaves the file's signature list empty, although the import side reads one. Example: A 3/4 clip of four bars is exported and opened in another DAW or a notation program. With no signature in the file it is taken as 4/4, so the bar lines fall in the wrong places and the clip shows as three bars.

**Fix:** Write the clip's signature, or the Set's where the clip has none, at the start of the file.
