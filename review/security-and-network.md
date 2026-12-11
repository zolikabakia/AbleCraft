# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(148).md`](../ISSUES(148).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.
- **Note:** 2026-12-09 18:03 UTC. No test can tell the fix apart: tokens from the old hasher were also 64 hex digits and different each time. Which source the bytes come from can only be read.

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

### - [x] 192. A copy joining Network Sync can switch the session to its own tempo (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. A copy that has heard nobody for 1.5 s is no longer a newcomer, so one joining later takes its tempo.
- **Note:** 2026-12-07 01:31 UTC. A copy that played alone is no longer a newcomer, but a newcomer's first message can still win on its id: see #480.
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. With #480: a copy still joining sends its tempo with stamp 0 until it has heard the session or the join window has passed, so it can't switch the session to its tempo.
- **Note:** 2026-12-09 18:03 UTC. With #480 (verified), but the 1.5 s rule - a copy alone that long is no longer a newcomer - runs in the network thread, and `a_joining_copy_cant_switch_the_session` sets `fresh` by hand. Needs a try-out with two running copies.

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
- **Note:** 2026-12-09 18:03 UTC. Needs a hosted plug-in with more than 256 controls: built-in devices have fewer, and a hosted plug-in's list comes only from loading it.

`src/mcp.rs:504`: the control's index `k` is stored with `k as u8`, which wraps (also line 501, and `src/detail.rs:631`). On a VST3 synth with 600 parameters, mapping an LFO to parameter 300 stores 44, so the LFO moves parameter 44 (say the master volume) while the answer says 300.

**Fix:** refuse `k > u8::MAX` with an error, or widen the model's target index.

### - [x] 368. Network Sync shows as on with no error when its thread cannot start (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. A failed thread start is reported in `state.error`.

`src/netsync.rs:259`: `NetSync::start` turns a spawn failure into `thread: None` with `.ok()`, leaving `state.error` empty and `port` at 0, so Settings shows it on and the person sees no reason the other copies never sync.

**Fix:** on `Err`, set `state.error` to the spawn error so the setting reports it.
