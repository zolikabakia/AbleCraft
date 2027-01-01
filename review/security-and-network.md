# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(206).md`](../ISSUES(206).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)
- **Note:** Validation 2026-12-23 (separate reviewer): no test can tell the sources apart: the fallback (four SipHash outputs with random keys) is also 64 hex digits and different every call; `new_token` (src/mcp_live.rs:514) does use `getrandom::fill` at `f7375684`. Confirmable by reading only, unless the random source is made injectable.

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.
- **Note:** 2026-12-09 18:03 UTC. No test can tell the fix apart: tokens from the old hasher were also 64 hex digits and different each time. Which source the bytes come from can only be read.
- **Re-checked:** 2026-12-20 UTC, `new_token` still takes 32 bytes from `getrandom::fill` (`src/mcp_live.rs:498`); the fix is in place at `156ab2cb`, but no test can fail without it, so it stays here (separate validation)

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [x] 1588. With Start/Stop Sync on, a copy that is only joining a Network Sync session can start playing by itself (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `netsync.rs`: a copy is `joining` until it hears one that is the session (its stamps are above 0), its join window passes, or something is done here; while it is, what the transport does is taken over and not acted on. Another newcomer's packet no longer ends that. Looked at every use of `fresh` beside it. Found with it: a tempo set by hand in the moment another copy's join window ended had the same stamp as that copy's automatic one, and the higher id won: a change by hand now starts at 2 (the cause of `two_copies_find_each_other_and_share_the_tempo` failing once in a busy run).
- **To verify:** `netsync::tests::joining_beside_another_newcomer_starts_nothing`, `a_tempo_set_by_hand_wins_over_a_join_window_ending`

`src/netsync.rs:279`: `take` ends the "fresh" state on the first packet from any copy, including another newcomer, so the running session's older start is then treated as a live one. Example: A is playing with run stamp 5. B and C are opened at about the same time with Start/Stop Sync on. C hears newcomer B first, which clears `fresh`, then hears A's packet with a newer run stamp. `run_events` goes up and C starts playing, although joining is meant to note the session's state without acting on it.

**Fix:** For the transport, keep the joining state until a copy that already is the session (stamp 1 or more) has been heard or the join window has passed.

### - [x] 1684. An assistant connected through `--mcp-stdio` gets no answer to anything else while one call is waiting (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. The stdio bridge passes each call on with a thread of its own, up to six at once: one answered within 250 ms is waited for, so calls keep their order; while one waits, the next go on beside it. `initialize` is always waited for, as the others need its session.
- **To verify:** `mcp_live::tests::the_bridge_answers_others_while_one_waits`

`src/mcp_live.rs:604`: The bridge handles one line at a time and holds each until AbleCraft has answered, though AbleCraft itself can answer other calls meanwhile. Example: An assistant starts `export_audio` on a long Arrangement, which may take many minutes, and then sends `live_state` or a ping. The bridge doesn't read that line until the export has answered, so the assistant's program may take the server for dead and drop the connection.

**Fix:** Send each request from a thread of its own and write the answers as they come, with one lock on the output.

### - [x] 1685. Each run that scans plug-ins leaves an empty `plugin-scan-<process id>.lock` file in AbleCraft's folder for good (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `scan_guard::quitting` lets go of this copy's lock and deletes it when no bundle is noted; `take_hung`, at the next start, deletes the locks of copies that are gone and that are over a minute old. A running copy's stays.
- **To verify:** `plugins::tests::no_lock_file_stays_behind`

`src/plugins.rs:201`: `hold_lock` makes the file, but it is deleted only when the same copy also left a note of a hung plug-in, and neither a normal quit nor the next start removes it. Example: A person who uses CLAP or VST3 plug-ins starts AbleCraft every day. The first plug-in of each run makes the host scan, which creates a lock file under a new process id. No scan hangs, so nothing deletes them, and the folder gains one more stray file with nearly every run.

**Fix:** In `take_hung`, also delete every lock file whose owner is gone, and remove this copy's own at an orderly quit.

### - [x] 1686. On the stdio MCP server, a settings tool called with nothing to change still reports success and adds an undo step, so the next `undo` appears to do nothing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `set_tempo_key` and `set_mix` with nothing to change are refused as `set_clip` is, before an undo step is made; a send the Set has no return for is an error too. Looked through every tool of `mcp.rs` that changes settings.
- **To verify:** `mcp::tests::an_assistant_is_told_what_happened`

`src/mcp.rs:660`: `set_tempo_key` (line 439) does the same, while `set_clip` refuses such a call. Example: An assistant adds a track, then calls `set_tempo_key` with no arguments and is told it worked. It calls `undo` to remove the track, but only the empty step is undone and the track is still there.

**Fix:** Refuse the call when no setting is given, as `set_clip` does.

### - [x] 1687. When an assistant adds a clip to a scene slot that already holds one, the old clip is replaced and the answer only says the new one was put there (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `add_clip` in a scene names the clip it replaced, as in the Arrangement.
- **To verify:** `mcp::tests::an_assistant_is_told_what_happened`

`src/mcp.rs:555`: The Arrangement path of the same tool does say what it replaced. Example: Track 0, scene 0 holds the person's bass clip. An assistant calls `add_clip` for that slot, the bass clip goes, and the answer gives no hint of it, so neither the assistant nor the person knows to undo.

**Fix:** Name the replaced clip in the Session answer too.

### - [x] 1688. `add_clip` ignores `length_bars` when a `scene` is given and does not say so (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `length_bars` together with `scene` is refused, saying to give `bars`.
- **To verify:** `mcp::tests::an_assistant_is_told_what_happened`

`src/mcp.rs:549`: Example: An assistant calls `add_clip` with `scene: 0, length_bars: 8`. The clip is not made 8 bars long because of that setting, yet the call reports success, so the assistant goes on as if the length had been applied.

**Fix:** Refuse the combination, or say in the answer that the length was not used and which setting to use instead.

### - [x] 1689. `set_clip_notes` drops a `bars` value below 0.25 without saying so and leaves the clip's length as it was, while `add_clip` raises such a value to 0.25 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `set_clip_notes` holds `bars` to 0.25 to 256, as `add_clip` does; less was left out without a word.
- **To verify:** `mcp::tests::an_assistant_is_told_what_happened`

`src/mcp.rs:788`: Example: An assistant sends `set_clip_notes` with `bars: 0.125` to make a very short loop in a 4-bar clip. The notes change, the clip stays 4 bars long, and the call reports success.

**Fix:** Clamp it the same way, or refuse it with the smallest length allowed.

### - [x] 1690. Assistants and the control channel are told that Crop Clip and Create Follow Action Chain ran when the picked Session slot is empty and nothing was done (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. `arrange.zoom_back`, `clip.crop` and `clip.follow_chain` report that nothing was done when there was nothing to act on, and Create Follow Action Chain leaves an empty slot alone. Looked through the other commands of `command_run.rs` that always said done.
- **To verify:** `app::outside_tests::commands_with_nothing_to_act_on_say_so`

`src/command_run.rs:298`: `arrange.zoom_back` (line 283) does the same with no earlier zoom kept, because the check for "did anything change" covers only `edit.` and `create.` commands. Example: An empty Session slot is selected and an assistant runs `clip.crop`. `crop_session_clip` returns at once because the slot has no clip, but the command is reported as done and the assistant carries on as if the clip had been cropped.

**Fix:** Set `did = false` in these branches when there is nothing to act on.

### - [x] 1691. A request over 1 MiB is turned down with an empty 413 answer, so through the bridge the assistant reads only "AbleCraft answered 413: " (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)
- **Fixed:** 2027-01-01 01:09 UTC. A request may be 16 MiB, room for the 100,000 notes one call may hold, and the 413 answer says how big the request was, what the limit is, and to send it in parts; the bridge passes that on. Added the same day: a body that big has more than ten seconds to arrive, and the bridge takes an answer that is all there although Windows then resets the connection - with 100,000 notes that happened whenever all the tests ran together, and the answer was lost.
- **To verify:** `mcp_live::tests::a_request_past_the_limit_says_the_limit` (in the whole suite), `mcp_live::tests::an_answer_is_whole_when_its_length_is_there`, `mcp_live::tests::a_big_request_may_arrive_slowly`

`src/mcp_live.rs:438`: The note tools accept up to 100,000 notes a call, which is several MB of JSON, so the allowed size can't be reached. Example: An assistant writes a dense clip of about 30,000 notes with `set_clip_notes`, within the stated note limit. The JSON is over 1 MiB, the call fails with "AbleCraft answered 413: ", and nothing tells the assistant to split the notes over smaller calls.

**Fix:** Name the limit in the 413 answer and make it fit the note limit, or lower the note limit to match.

### - [ ] 1732. The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested (Low)

- **Status:** Open
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)

`src/mcp_live.rs:329`: The assistant server now accepts Host and Origin names it refused before: any 127.x.x.x and the long spelling of ::1. The commit names the 127.x.x.x part, not the IPv6 one, and no test holds either. Every such request still needs the token, and the server still listens on 127.0.0.1 only, so I found no way in through it. Example: Raw requests with the right token, old program against one built from 24f7a6c8f: Host 127.0.0.2, 127.0.0.2:PORT, 127.255.255.254:PORT, [0:0:0:0:0:0:0:1]:PORT and Origin http://127.0.0.2:PORT, http://127.9.9.9, http://[0:0:0:0:0:0:0:1] gave 403 before and 200 now. The other 89 cases answered the same.

**Fix:** Check for the three old names before calling host_matches_loopback, or keep it and hold the wider set in only_this_computer_names_pass.
