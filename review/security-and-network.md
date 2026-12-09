# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [x] 8. Anyone on the network can change tempo and start/stop (Info)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); a forged "bye" packet (`src/netsync.rs:339`) also removes any peer from the list
- **Fixed:** 2026-12-08 16:38 UTC, on top of commit `394002a`. Said next to the setting (Settings, Network Sync): there is no pairing or password; any device on the network can change the tempo and, with Start/Stop Sync, start and stop playback; switch it off on a network you don't trust (`NET_SYNC_OPEN`). The optional shared key stays for later.

By design (as with Ableton Link) Network Sync has no pairing or password: with it on, any device on
the same network can set the tempo and, when Start/Stop Sync is on, start and stop the transport.

**Fix:** say so next to the Network Sync setting. If it matters later, add an optional shared
session name or key that packets must carry (an HMAC over the packet with the key).

### - [x] 29. A stream of UDP packets stops Network Sync from sending (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. At most 64 messages are read a round, then sending, expiry and the trim go on.

`src/netsync.rs:319`: the receive loop only ends when `recv_from` returns an error. While packets
keep arriving (even ones that fail `decode`), the sending, peer expiry and trim update below it
never run. Junk sent to port 20809 faster than it is read makes the other copies drop this one,
and its own peer list and trim go stale.

**Fix:** handle at most a fixed number of datagrams per round (say 64) or a time budget, then go on
to sending and expiry.

### - [x] 126. On Windows, another user can take over AbleCraft's hand-over pipe (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-08 16:38 UTC, on top of commit `394002a`. The Windows hand-over pipe's name holds a random secret kept in AbleCraft's folder in the user's own profile (`single::pipe_secret`), so another account can't know the name to make the pipe first. The server's user isn't checked: the name is what keeps it private.

`src/single.rs:63`: the pipe is the predictable, global `\\.\pipe\ablecraft-<USERNAME>`, and any
server answering on it counts as a running AbleCraft (the module comment says only this user can
reach it, which is not true of named pipes). Another account on a shared PC that creates it first
receives every launch's Set paths, and AbleCraft never opens.

**Fix:** name the pipe after the user's SID or session, create it with an access list for the
current user only and `FILE_FLAG_FIRST_PIPE_INSTANCE`, and check the server's user before handing
paths over.

### - [x] 192. A copy joining Network Sync can switch the session to its own tempo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. A copy that has heard nobody for 1.5 s is no longer a newcomer, so one joining later takes its tempo.
- **Note:** 2026-12-07 01:31 UTC. A copy that played alone is no longer a newcomer, but a newcomer's first message can still win on its id: see #480.
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. With #480: a copy still joining sends its tempo with stamp 0 until it has heard the session or the join window has passed, so it can't switch the session to its tempo.

`src/netsync.rs:207` (`State::take`): `fresh` is cleared only when a packet is heard, so a copy that has played alone is still fresh when a second copy appears. Both then take each other's tempo and stamp, and the higher id decides. Copy A plays alone at 128 BPM; copy B starts at 100 BPM. If A's id is lower, A keeps 100 and B moves to 100: the running session jumps to the newcomer's tempo, about half the time. Even when it settles back, A's tempo flickers for about 200 ms during playback.

**Fix:** clear `fresh` once a copy has sent for a while without hearing anyone, or carry a "joined" flag or start time in the packet so only the newer copy takes the other's tempo.

### - [x] 195. In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. In live mode `save_set` first takes each hosted plug-in's state from its running instance (`App::take_hosted_states`, shared with File > Save).

`src/mcp.rs:450` writes `serde_json::to_string(&self.song)`, skipping `App::set_json_of`, which asks the engine for each CLAP/VST3 plug-in's state first. The person tweaks a VST3 synth without saving, an assistant calls `save_set {file:'mix'}`, and MCP/mix.ablecraft reopens with the old patch (or the defaults if the Set was never saved). The same gap as #148.

**Fix:** in live mode, save through `set_json_of`, for example by handling `save_set` in `mcp_live.rs` the way `export_audio` is handled.

### - [x] 196. An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. An assistant's export is refused while the Set holds hosted plug-ins, with the way that works (File > Export Audio): their instances must be made on the interface's thread.

`src/mcp_live.rs:1496`: `export_with` runs `Rt::new_offline` and `sync` on the `mcp-export` worker thread, which call `plugins::create` there, though `src/plugins.rs` says instances must be created on the UI thread (VST3 and CLAP expect activation there). The cloned Set's `d.state` is also not refreshed from the engine. With a VST3 instrument in the Set, some plug-ins crash or deadlock, taking AbleCraft and unsaved work with them; those that survive render the patch from the last save, not the one playing.

**Fix:** before handing the copy to the worker, fill each hosted device's `state` the way `set_json_of` does; create the hosted instances on the UI thread, or refuse an MCP export while the Set has hosted plug-ins.

### - [x] 364. `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `map_modulator` refuses a control past the 256th; the Device View's modulator and lane menus list the first 256.

`src/mcp.rs:504`: the control's index `k` is stored with `k as u8`, which wraps (also line 501, and `src/detail.rs:631`). On a VST3 synth with 600 parameters, mapping an LFO to parameter 300 stores 44, so the LFO moves parameter 44 (say the master volume) while the answer says 300.

**Fix:** refuse `k > u8::MAX` with an error, or widen the model's target index.

### - [x] 368. Network Sync shows as on with no error when its thread cannot start (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. A failed thread start is reported in `state.error`.

`src/netsync.rs:259`: `NetSync::start` turns a spawn failure into `thread: None` with `.ok()`, leaving `state.error` empty and `port` at 0, so Settings shows it on and the person sees no reason the other copies never sync.

**Fix:** on `Err`, set `state.error` to the spawn error so the setting reports it.

### - [x] 446. `app.command` answers 'unknown command' for commands that exist but can't run here (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `app.command` tells a command with nothing to act on here apart from an unknown id.

`src/control.rs:114`: `run_command` returns false both for unknown ids and for ones with nothing to do (`clip.crop` with no MIDI slot selected, `src/command_run.rs:239`–242; `edit.delete_time` and `edit.consolidate` outside the Arrangement), and the reply sends the script to `app.commands`, where the id is listed.

**Fix:** return an 'unavailable here' error separately from 'unknown id' (check `COMMANDS` first).

### - [ ] 493. At the 'Play & navigate' level an assistant can edit the Set through `view.take_lanes` (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mcp_live.rs:75`: every `view.*` command is level 1, but `view.take_lanes` (`toggle_take_lanes`) flips `track.show_takes` and calls `self.changed()`, an undoable edit that marks the Set unsaved. With 'Play & navigate', whose text promises no edits, `run_command {id:'view.take_lanes'}` toggles the take lanes, adds an undo step and leaves the Set unsaved.

**Fix:** Give `view.take_lanes` level 2, and check every level-1 command for edits to `self.song`.

### - [ ] 494. At the 'Play & navigate' level an assistant can change the person's saved settings through View zoom (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mcp_live.rs:75`: `view.zoom_in` and `view.zoom_out` call `set_ui_zoom`, which writes `prefs.ui_scale` and saves the preferences, and `view.expand_clip_view` changes `prefs.detail_h`, though `command_level`'s doc says commands that change the person's setup are never offered. Ten `view.zoom_in` calls leave the interface at 200 %, saved, after a restart too.

**Fix:** Hold these back (return None), as `options.computer_keyboard` already is, or give them a higher level.

### - [ ] 495. `set_clip_notes` takes any clip length and any note start or length (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mcp.rs:562`: `bars` is only checked to be finite and at least 0.25, so `c.length = b * bar` can be 1e12 bars, and `parse_notes` only checks starts and lengths are finite and positive, so 1e300 passes and `start + len` can overflow to infinity. `add_clip` holds these to 256 bars and `MAX_BAR` for this reason. `set_clip_notes {track:0, scene:0, bars:1e12, notes:[{pitch:60,start:1e300,length:1e300}]}` succeeds, and looping, consolidating, capturing or drawing that clip works on vast or infinite ranges.

**Fix:** Clamp `bars` to 0.25..=256 as `add_clip` does, and bound each note's start and length (for example start + length <= (MAX_BAR+1) * bar).

### - [ ] 496. `run_command` reports success for commands that did nothing (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/command_run.rs:67`: `edit.ungroup` with no group selected, `edit.freeze_track` with no track or an empty track, `create.fade` with nothing to fade, `session.launch_selected` outside the Session View and similar arms fall through to `true`, while the MCP `run_command` tool (`src/mcp_live.rs:1143`) and the control channel's `app.command` rely on `false` for 'nothing to do right now'. With no track selected, `run_command {id:'edit.freeze_track'}` answers 'Ran Freeze Track', and the assistant believes the track is frozen.

**Fix:** Make these arms return false when they have nothing to act on.

### - [ ] 497. `wait_for_change` ends on an assistant's own edits, not only the person's (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mcp_live.rs:693`: `LiveSnap.edits` is `edit_gen`, which every assistant edit also bumps, though the tool promises to wait for the person's next edit. An assistant waiting while another assistant (or a second connection) calls `add_clip` is told at once that the Set was edited, as if the person had acted.

**Fix:** Count only the person's edits (a separate generation, or `edit_gen` read after each MCP call), or say in the tool's description that any edit ends the wait.

### - [ ] 498. The MCP server refuses a valid token when the client writes 'bearer' in another case (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mcp_live.rs:369`: the Authorization check uses `strip_prefix("Bearer ")`, which is case-sensitive, but the HTTP auth scheme is not (RFC 7235), so a client library sending `Authorization: bearer <token>` with the right token always gets 401 'missing or wrong access token'.

**Fix:** Split on the first space and compare the scheme with `eq_ignore_ascii_case("bearer")`.

### - [ ] 500. Requests queued when the MCP server restarts get a 504 timeout instead of a clear refusal (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mcp_live.rs:855`: on a restart (a new token, a port change, MCP switched off) the server is dropped with its receiver, so requests still queued in its channel are dropped unanswered; their connection threads see `Disconnected` from `rrx.recv_timeout` and answer 504 'AbleCraft did not answer in time'. Clicking 'New token' while an assistant's `add_clip` is queued gives it a timeout, and it may retry against the old token.

**Fix:** Drain `server.rx` before dropping the server and answer each request with `refuse(..., "the MCP settings changed")`, as already done for pending changes and waits.
