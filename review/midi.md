# Code review findings: MIDI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(145).md`](../ISSUES(145).md).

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
- **Validation 2027-01-01 (separate reviewer), broken:** Test `engine::wait_tests::tracks_on_one_channel_keep_their_own_time` fails with the per-track order out, and the early track and the External Instrument now keep their time. But the fix brings in a hanging note: `Rt::back_to_arrangement` and `back_to_arrangement_track` (src/engine.rs:4075 and 4082) send the note-offs as track 0, so they no longer queue behind the track's own waiting note-ons. Run: a session clip plays a hardware synth, another track's Track Delay goes from -500 to 0 ms, and Back to Arrangement is pressed within about half a second: in 58 of 80 tries a note-off went out before its note-on and the note stayed on. The same trial hung none with the old per-channel order. Fix: give `Out` the track's uid in both (`track: *uid` and `track: uid`), and test Back to Arrangement just after the wait got shorter.
- **Found:** 2027-01-01 06:19 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. What waits for an outside synth is kept in the order it is due, and only messages of the same track and channel (or the clock's on a port) keep their order among themselves
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: Back to Arrangement, for one track or all, sends its note-offs in the track's own name, so they wait behind its notes still waiting. Looked at the other messages sent as track 0: only the clock's
- **To verify:** `engine::wait_tests::tracks_on_one_channel_keep_their_own_time`; for the last fix: `engine::wait_tests::back_to_arrangement_leaves_no_outside_note_on` (40 moments after the wait got shorter, one track and all)

`src/engine.rs:6705`: `Out::to` makes every message due no sooner than the last one still waiting on that port and channel, whichever track or note it belongs to. This came in with #1584's waiting queue. Example: Tracks A and B both play port 'Synth', channel 1, through MIDI To. A has Track Delay -100 ms, so pdc.total is 4,800 samples, A's wait is 0 and B's is 4,800. While any message from B is queued, A's note gets `due = max(B's due, now)` and sounds up to 100 ms late, in step with B instead of 100 ms ahead. An External Instrument (wait 0) sharing the channel with a MIDI To track is delayed the same way, though Delay Compensation has already counted its round trip, so its returned sound is late in the mix.

**Fix:** Keep the order only where it matters (a note-off after its own note-on, and controllers within one track), for example by ordering per track, and insert each message by its due time.
