# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(192).md`](../ISSUES(192).md).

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

### - [x] 1750. A track set to play early on a hardware synth loses its lead, and an External Instrument plays late, when another track sends to the same MIDI port and channel with a longer wait (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. What waits for an outside synth is kept in the order it is due, and only messages of the same track and channel (or the clock's on a port) keep their order among themselves
- **To verify:** `engine::wait_tests::tracks_on_one_channel_keep_their_own_time`

`src/engine.rs:6705`: `Out::to` makes every message due no sooner than the last one still waiting on that port and channel, whichever track or note it belongs to. This came in with #1584's waiting queue. Example: Tracks A and B both play port 'Synth', channel 1, through MIDI To. A has Track Delay -100 ms, so pdc.total is 4,800 samples, A's wait is 0 and B's is 4,800. While any message from B is queued, A's note gets `due = max(B's due, now)` and sounds up to 100 ms late, in step with B instead of 100 ms ahead. An External Instrument (wait 0) sharing the channel with a MIDI To track is delayed the same way, though Delay Compensation has already counted its round trip, so its returned sound is late in the mix.

**Fix:** Keep the order only where it matters (a note-off after its own note-on, and controllers within one track), for example by ordering per track, and insert each message by its due time.

### - [x] 1755. Changing a track's MIDI To port or channel while a note with expression plays leaves the old hardware synth bent and with a 12-semitone bend range, and the new one plays the bends at the wrong size (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. The track remembers which outside synths it told of a bend: one it no longer plays gets its bend range, bend, pressure and slide back, and the new one is told from the start. A deleted track lets go of its outside notes, pedal and bends the same way
- **To verify:** `engine::playback_tests::a_bent_note_sent_elsewhere_leaves_its_synth_at_rest`

`src/engine.rs:5160`: `expr_on` and `expr_sent` are kept per track, not per destination: the range goes out only when expression starts, and the reset goes only to the destination in force when it ends. Notes and the pedal do remember where they went (`ext_on`, `ext_pedal`). Example: A clip's long note bends up 7 semitones on 'Synth A', which was sent the 12-semitone range. MIDI To is changed to 'Synth B' during the note. Synth B gets the next bend values without the range message, so at its usual 2 semitones it bends about 1.2 instead of 7. When the note ends, only Synth B is sent the centred bend and the 2-semitone range, so Synth A stays detuned and its bend wheel stays six times too strong until it is reset by hand.

**Fix:** Remember the port and channel the expression went to; when they change, send the reset there and start the expression afresh on the new one.

### - [x] 1758. An external MIDI clock at the slowest tempos is never followed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. A gap counts as a stop only past 200 ms: a tick at 20 BPM is 125 ms, and may come another 46 ms late
- **To verify:** `midi_in::tests::a_slow_clock_is_followed`

`src/midi_in.rs:212`: `ClockFollow::tick` clears its count when two ticks are more than 125 ms apart, but 125 ms is exactly one tick at 20 BPM, the lowest tempo AbleCraft accepts. Any jitter, or a sender that emits ticks once per audio buffer (the case #1589 added), goes over it. Example: A drum machine sends clock at 20 BPM with 1 ms of jitter: about every second gap is over 125,000 us, `stamps` is cleared each time, the 25 ticks needed are never reached, and the Set's tempo never changes. The same happens at 30 BPM (83 ms ticks) from a program that sends on 46 ms buffer edges, where gaps reach about 129 ms.

**Fix:** Allow a gap well above the slowest tick, for example 200 ms (still under CLOCK_QUIET), and test 20 BPM with jitter and 30 BPM in buffer-sized steps.
