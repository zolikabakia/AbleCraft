# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [x] 2. Network Sync takes gossiped addresses without limit or check (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `decode` refuses more than 16 gossiped addresses; only private, link-local and loopback addresses are kept; `known` and `peers` hold 32 each (the longest unheard go); `targets` uses a set. Tested in part (`packets_are_bounded_and_bars_of_other_lengths_agree`).

`src/netsync.rs:345`: every address in a received packet's peer list goes into `known`, and
`targets()` (`:433`) sends each message to every known address, five times a second, for 4.5 s
after it was last heard of. A packet may list up to 255 addresses (`n` is a byte, while `MAX_GOSSIP`
only limits what AbleCraft sends), and nothing limits how many packets or ids arrive. So any device
on the network can make AbleCraft send a steady stream of UDP to any addresses it names, including
on the internet, and grow `known` and `peers` without bound (`targets` is also quadratic in their
size). Network Sync is off by default (`src/prefs.rs:260`), so this matters once it is turned on.

**Fix:** in `Packet::decode`, refuse `n > MAX_GOSSIP`. Only keep gossiped addresses that are
private, link-local or loopback (`Ipv4Addr::is_private`, `is_link_local`, `is_loopback`), or in the
sender's own subnet. Cap `known` and `peers` (for example 32 each, dropping the oldest), and use a
`HashSet` in `targets`.

### - [x] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [ ] 8. Anyone on the network can change tempo and start/stop (Info)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); a forged "bye" packet (`src/netsync.rs:339`) also removes any peer from the list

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

### - [ ] 125. The single-instance listener can be stalled or made to use up memory (Low)

- **Status:** Fixed in part, see #458
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 3)
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. Each hand-over is read on a short thread of its own, at most 256 KB, with at most 8 at once, so a stalled or endless client holds up neither the next launches nor the memory.

`src/single.rs:119`: `BufReader::lines()` reads a whole line before the 4096-byte check, so a local
client sending bytes without a newline grows the buffer without limit; and one that connects and
never closes blocks the single-threaded loop, so later launches' Sets never open.

**Fix:** read with a size cap, set a read timeout, or handle each connection on its own short
thread.

### - [ ] 126. On Windows, another user can take over AbleCraft's hand-over pipe (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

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

`src/netsync.rs:207` (`State::take`): `fresh` is cleared only when a packet is heard, so a copy that has played alone is still fresh when a second copy appears. Both then take each other's tempo and stamp, and the higher id decides. Copy A plays alone at 128 BPM; copy B starts at 100 BPM. If A's id is lower, A keeps 100 and B moves to 100: the running session jumps to the newcomer's tempo, about half the time. Even when it settles back, A's tempo flickers for about 200 ms during playback.

**Fix:** clear `fresh` once a copy has sent for a while without hearing anyone, or carry a "joined" flag or start time in the packet so only the newer copy takes the other's tempo.

### - [ ] 194. An assistant can put instruments and MIDI effects where the interface would not (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/mcp.rs:313`: `add_device` and `add_track` push whatever `make_device` returns onto the end of the chain, skipping the rules `place_device` and Paste Device enforce (an instrument only on a MIDI track and replacing the old one, MIDI effects before the instrument). `add_track {kind:'audio', sound:'Sub Bass'}` gives an audio track with a synth; `add_device` of a second synth on a MIDI track puts it behind the effects, where it is never heard; an arpeggiator added this way lands after the instrument and does nothing. The same class as #70.

**Fix:** apply `place_device`'s rules in `add_device` and `add_track`, or refuse those cases with an error the assistant can read.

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

### - [ ] 361. Nothing limits how many devices or notes an assistant adds in one call (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp.rs:300`: `add_track` pushes one device per `effects` entry, `parse_notes` (line 141) takes any number of notes, `set_clip_notes` with mode "add" keeps adding to the clip, and each edit keeps a full copy of the Set for undo (up to 100). In live mode one 1 MB `add_track {effects:["mod_lfo", ... 100k times]}` puts about 100k devices on one track, all built under the engine lock on the UI thread; in `--mcp` mode, 100 `set_clip_notes` add calls of 8 MB each leave 100 undo copies of a growing clip, tens of GB.

**Fix:** cap `effects` (for example 32), notes per call and notes per clip (for example 100k), and refuse a call that goes past a cap; in live mode, also cap devices per track.

### - [x] 364. `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `map_modulator` refuses a control past the 256th; the Device View's modulator and lane menus list the first 256.

`src/mcp.rs:504`: the control's index `k` is stored with `k as u8`, which wraps (also line 501, and `src/detail.rs:631`). On a VST3 synth with 600 parameters, mapping an LFO to parameter 300 stores 44, so the LFO moves parameter 44 (say the master volume) while the answer says 300.

**Fix:** refuse `k > u8::MAX` with an error, or widen the model's target index.

### - [x] 365. MCP tools count bars from 1 in `live_state` and from 0 everywhere else (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `live_state` counts bars from 0 (the beat within the bar from 1), as every tool's `bar`; `transport` says 'moved to bar N (counted from 0)'.

`src/mcp_live.rs:1047`: `live_state` gives `bar` and `loop.start_bar` counted from 1 (`floor + 1`), while `transport`, `add_clip` and `set_info` (`src/mcp.rs:221`, `:547`, `:350`) count from 0, and `transport` answers 'moved to bar {b+1}'. At the start of the Set `live_state` says bar 1; `add_clip {bar: 1}` then lands on the second bar.

**Fix:** use one convention for every tool (0-based like the input schemas, or say 1-based in their descriptions and convert).

### - [x] 366. An MCP export that outlasts the HTTP wait keeps rendering and blocks every later export (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. The export render stops (an error, no file) once the 30-minute answer time has passed (`export_by`, `render_until`'s deadline).

`src/mcp_live.rs:1496`: `answer_wait` gives up after the 60 s confirmation window plus 30 min 15 s, but the `mcp-export` thread has no time limit and cannot be cancelled. A 20-minute Arrangement with heavy hosted plug-ins rendering for 45 minutes gets a 504 at about 30 minutes, and every retry is refused as 'still rendering' while the first render fills a ~460 MB buffer nobody collects.

**Fix:** give the render a deadline or a cancel flag that `render_until` checks, and answer the export as failed when it is reached.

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

### - [ ] 458. Eight idle connections still stop the single-instance listener for good (Low)

- **Status:** Open
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)

`src/single.rs:127`: each hand-over is read on its own thread with no read timeout, and `BUSY` goes down only when the read ends, so 8 local connections that never send or close fill `HANDOVERS_AT_ONCE`; every later launch's hand-over is dropped and double-clicking a .ablecraft file opens nothing. The rest of #125 is fixed.

**Fix:** set a read timeout of a few seconds on each connection (or a deadline on the reader thread) so a stalled sender gives up its slot.

### - [ ] 463. Network Sync drops gossiped addresses on VPNs and LANs with public addresses (Low)

- **Status:** Open
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)
- **Re-checked:** 2026-12-06 01:08 UTC, still present (second pass over the fix rounds)

`src/netsync.rs:373`: only RFC 1918, link-local and loopback addresses are kept from gossip, so copies on a Tailscale network (100.64.0.0/10) or a LAN with public addresses that know each other only through a third copy never sync directly, and fall apart when that copy leaves.

**Fix:** also accept 100.64.0.0/10 and addresses in the subnet of a fixed peer or the sender, or rely on the new `MAX_PEERS`/`MAX_GOSSIP` limits instead of an address-class filter.

### - [ ] 466. Every MCP message, read-only ones too, makes the next edit run the full Set check (Low)

- **Status:** Open
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)
- **Re-checked:** 2026-12-06 01:08 UTC, still present (second pass over the fix rounds)

`src/mcp_live.rs:1416`: `mcp_handle` sets `outside_edit = true` for every message (`live_state`, `set_info`, wait polling), and the flag stays until the next edit, so while an assistant polls, the person's knob or fader drag in a big Set runs `sanitize()` over the whole Set after every poll - the cost #327 and #335 removed.

**Fix:** set `outside_edit` only after a call that changed the Set (for example when `edit_gen` moved).

### - [ ] 468. A forged Network Sync stamp can still freeze the tempo, and now also cuts honest copies off (#27 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-06 01:08 UTC, commit `2ad3cf7` (second, high-effort pass over the fix rounds 90-100 in `engine.rs`, `model.rs`, `app.rs`, `netsync.rs`)

`src/netsync.rs:128`: `decode` accepts a stamp equal to `MAX_STAMP` (2^48), and `set_tempo`/`set_run` (:200, :209) then step this copy's own stamp past it, so every other copy drops that copy's packets whole. One packet with `tempo_st = (1<<48, u64::MAX)` is adopted by every copy; the next tempo change sends 2^48+1 and tempo, start/stop and phase from that copy stop arriving until restart. #27, removed as verified, comes back in this form.

**Fix:** never let a local stamp pass `MAX_STAMP` (saturate at it), and refuse a stamp that jumps far ahead of the one held, not only one near the top.
