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

### - [x] 647. Control-surface and pad-grid lights wait on a full MIDI-out queue while holding the engine lock (#30's fix doesn't cover them) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed:** 2026-12-18 09:40 UTC, on top of commit `db2c9837`. `grid_feedback` and `surface_feedback` send through a new `App::send_lights`, which takes a copy of the queue's sender under the engine lock, lets the lock go and uses `try_send`; on a full queue it stops and the caller resets its feedback state, so every light is sent again on a later frame instead of staying wrong.
- **To verify:** `app::app_tests::surface_lights_never_wait_on_a_full_queue`: with a full queue nobody reads, both feedback calls return at once and the grid's lights are due again. The builder saw it fail with the old waiting send (3.0 s, until the test's watchdog emptied the queue).
- **Re-checked:** 2026-12-20 10:58 UTC, the fix works for what it was about (its test `surface_lights_never_wait_on_a_full_queue` fails with the old waiting send, checked by a separate validation), but it brought #720: resetting all lights on a full queue keeps the queue full
- **Fixed (the rest):** 2026-12-21 21:38 UTC. Its rest (#720) fixed with it: lights no longer go through the notes' queue at all, nor reset on a full one (see #720); they still never wait and take no engine lock to send
- **To verify (the rest):** app::app_tests::surface_lights_never_wait_on_a_full_queue (now on the lights' own queue: returns at once and keeps what didn't go out) and app::app_tests::a_stalled_light_port_settles_and_leaves_the_notes_queue_alone

`src/app.rs:5995`: `surface_feedback` (line 6034) and `grid_feedback` (line 5995) send with the blocking `SyncSender::send` on the 4096-message MIDI-out queue from `src/midi_out.rs`, and do it under `self.engine.lock()`. midi_out.rs keeps that queue fixed so a stuck port drops messages instead of waiting (#30), but these two senders still wait. Example: a surface's driver hangs inside `c.send`; the audio thread's clock `try_send`s fill the queue; the next frame's `tx.send` blocks for good with the engine locked, and the window and audio hang.

**Fix:** Use `try_send` and drop the message when the queue is full, and release the engine lock before sending.

### - [x] 720. After the MIDI-out queue fills once, pad-grid and surface lights keep it full for good and crowd out note output (#647's fix brought it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:58 UTC, commit `156ab2cb` (medium review of part 6a, files as they stand, asked for one part at a time)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#647's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.
- **Fixed:** 2026-12-21 21:38 UTC. On top of commit 60b81529. The cause: #647's fix made light sends never wait, but on a full queue it reset every light, so each frame sent them all again into the 4096-message queue the notes, note-offs and clock share, and a slow port never recovered. Now lights have a queue of their own to the MIDI-out thread (MidiOut::lights_tx, 1024), which sends every note and clock message waiting before a few lights at a time; the app sends lights from a backlog (light_backlog: a newer state of a light takes an older one's place) without the engine lock, and what doesn't fit waits for a later frame - nothing is reset, so after a stall each light goes out once
- **To verify:** app::app_tests::a_stalled_light_port_settles_and_leaves_the_notes_queue_alone (a light queue of 8 unread for five frames, then read: fails with #647's behaviour, 8 lights every frame for good, and lights in the notes' queue)

`src/app.rs:5991`: `send_lights` returns false on Full and the callers then `grid_fb.reset()` / `surface_fb.reset()`, so the next frame resends every light, fills any freed slot and hits Full again; a port that drains slower than about 100-200 messages times the frame rate never recovers. The engine's notes, note-offs and clock to other ports go through the same queue and thread (midi_out.rs:26) and are dropped. Before #647 only the changed lights were sent after a stall. Example: a Launchpad on a slow or briefly stalled port fills the 4096-message queue once; from then on every frame refills it, and a synth on another port loses note-offs, so notes hang.

**Fix:** Don't reset the whole light state on Full: keep the unsent tail, or resend everything only after the queue has drained (or at most every N ms), and let lights use only part of the shared queue.
