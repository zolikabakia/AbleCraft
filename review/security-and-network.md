# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 2. Network Sync takes gossiped addresses without limit or check (Medium)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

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

### - [ ] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [ ] 7. A symbolic link in the MCP folder leads outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the same gap is in `src/control.rs:75`, see #32

`src/mcp.rs:90` (`inside`) refuses `..`, absolute paths and drive letters, but a link inside the MCP
folder (`mixes -> /home/me`) still lets `open_set`, `save_set` and `export_audio` reach other
folders. Only someone who can already write to that folder can make such a link.

**Fix:** after joining, `canonicalize` the parent folder and check it `starts_with` the
canonicalized MCP folder; for a new file, check its parent, and refuse when the file itself is a
link (`symlink_metadata`).

### - [ ] 8. Anyone on the network can change tempo and start/stop (Info)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); a forged "bye" packet (`src/netsync.rs:339`) also removes any peer from the list

By design (as with Ableton Link) Network Sync has no pairing or password: with it on, any device on
the same network can set the tempo and, when Start/Stop Sync is on, start and stop the transport.

**Fix:** say so next to the Network Sync setting. If it matters later, add an optional shared
session name or key that packets must carry (an HMAC over the packet with the key).

### - [x] 26. One forged Network Sync packet stops playback (High)

- **Status:** Verified
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca` (part 2 of the full `src/` review)
- **Re-checked:** 2026-12-04 05:02 UTC, still present (part 2, second pass)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `decode` refuses bps outside 0-20, quantum outside 0-1024 and a phase outside 0..quantum; `set_trim` stores 0 for a value that is not finite.
- **Verified:** 2026-12-04 05:42 UTC, by the test `messages_go_there_and_back`

`src/netsync.rs:116` (`Packet::decode`) only checks that `phase` and `bps` are finite. With
`phase = bps = f64::MAX`, `session_now` (`:427`) overflows to infinity, `rem_euclid` makes it NaN,
and `trim_for` (`:375`) passes the NaN through (`NaN.abs() < 0.002` is false, and `clamp` keeps
NaN). `readout.set_trim(NaN)` reaches the audio thread (`src/engine.rs:2540`,
`bpf = tempo * (1 + trim)`), the playhead becomes NaN and stays NaN: clips and automation stop
until the transport is reset.

**Fix:** in `decode`, refuse a `bps` outside about 0–20 and a `phase` outside 0–quantum; have
`set_trim` store 0 for any value that is not finite.

### - [ ] 27. One packet freezes the session's tempo for good (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/netsync.rs:188`: `take` copies any larger tempo stamp, so one packet with
`tempo_st.0 = u64::MAX` sets it everywhere (every copy passes it on). `set_tempo` then computes
`self.tempo_st.0 + 1`: in release builds that wraps to 0, so every later tempo change has the
lowest stamp and is undone by the next packet; in debug builds it panics while holding the state
lock. `set_run` (`:197`) has the same `+ 1`, so start/stop locks the same way. It lasts until every
copy on the network restarts.

**Fix:** in `decode`, refuse stamp counters above a sane limit (say 2^48); use `saturating_add` in
`set_tempo` and `set_run`.

### - [ ] 29. A stream of UDP packets stops Network Sync from sending (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/netsync.rs:319`: the receive loop only ends when `recv_from` returns an error. While packets
keep arriving (even ones that fail `decode`), the sending, peer expiry and trim update below it
never run. Junk sent to port 20809 faster than it is read makes the other copies drop this one,
and its own peer list and trim go stale.

**Fix:** handle at most a fixed number of datagrams per round (say 64) or a time budget, then go on
to sending and expiry.

### - [ ] 31. The MCP server accepts `Origin: null` and a missing Host (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/mcp_live.rs:357`: `Origin: null` is what sandboxed iframes, `data:` and `file://` pages send,
so the Origin check does not keep that web content out, and a request without a Host header is
accepted too. The access token still blocks such requests, so only one layer is weakened. The rest
of the MCP server held up: size and time limits, Host and token checks, connection slots and the
permission checks are sound.

**Fix:** refuse `Origin: null`, and refuse requests without a Host header (HTTP/1.1 requires it).

### - [ ] 32. A link in the Automation folder lets screenshots be written outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:18 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/control.rs:75` (`write_shot`) refuses `..`, absolute paths and drive letters, but joins the name
to `Automation/` without checking for links, the same gap as #7. With `Automation/out -> ~/.config`,
`ui.screenshot {path: "out/autostart.png"}` writes outside the folder.

**Fix:** as for #7: canonicalize the parent folder, check it is still under `Automation/`, and
refuse when the target is itself a link. One shared helper for both.

### - [ ] 125. The single-instance listener can be stalled or made to use up memory (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 3)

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

### - [ ] 192. A copy joining Network Sync can switch the session to its own tempo (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/netsync.rs:207` (`State::take`): `fresh` is cleared only when a packet is heard, so a copy that has played alone is still fresh when a second copy appears. Both then take each other's tempo and stamp, and the higher id decides. Copy A plays alone at 128 BPM; copy B starts at 100 BPM. If A's id is lower, A keeps 100 and B moves to 100: the running session jumps to the newcomer's tempo, about half the time. Even when it settles back, A's tempo flickers for about 200 ms during playback.

**Fix:** clear `fresh` once a copy has sent for a while without hearing anyone, or carry a "joined" flag or start time in the packet so only the newer copy takes the other's tempo.

### - [ ] 193. Copies with different time signatures never get in step and keep nudging each other's speed (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/netsync.rs:427`: each packet carries the sender's `quantum`, but the receiver wraps the peer's phase with its own (`session_now` `rem_euclid(q)`, then `trim_for(wrap(s - c, q))`). With A in 3/4 and B in 4/4, both at 120 BPM, B sees A's phase run 0→3 and jump to 0 while its own runs 0→4. The error swings by up to a beat each bar, so the trim switches between +5 % and −5 % and both copies audibly speed up and slow down.

**Fix:** use `p.quantum` per peer and compare beats modulo a common quantum (the beat phase modulo 1 when the quanta differ), or send an absolute beat count.

### - [ ] 194. An assistant can put instruments and MIDI effects where the interface would not (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/mcp.rs:313`: `add_device` and `add_track` push whatever `make_device` returns onto the end of the chain, skipping the rules `place_device` and Paste Device enforce (an instrument only on a MIDI track and replacing the old one, MIDI effects before the instrument). `add_track {kind:'audio', sound:'Sub Bass'}` gives an audio track with a synth; `add_device` of a second synth on a MIDI track puts it behind the effects, where it is never heard; an arpeggiator added this way lands after the instrument and does nothing. The same class as #70.

**Fix:** apply `place_device`'s rules in `add_device` and `add_track`, or refuse those cases with an error the assistant can read.

### - [ ] 195. In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/mcp.rs:450` writes `serde_json::to_string(&self.song)`, skipping `App::set_json_of`, which asks the engine for each CLAP/VST3 plug-in's state first. The person tweaks a VST3 synth without saving, an assistant calls `save_set {file:'mix'}`, and MCP/mix.ablecraft reopens with the old patch (or the defaults if the Set was never saved). The same gap as #148.

**Fix:** in live mode, save through `set_json_of`, for example by handling `save_set` in `mcp_live.rs` the way `export_audio` is handled.

### - [ ] 196. An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state (Medium)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)

`src/mcp_live.rs:1496`: `export_with` runs `Rt::new_offline` and `sync` on the `mcp-export` worker thread, which call `plugins::create` there, though `src/plugins.rs` says instances must be created on the UI thread (VST3 and CLAP expect activation there). The cloned Set's `d.state` is also not refreshed from the engine. With a VST3 instrument in the Set, some plug-ins crash or deadlock, taking AbleCraft and unsaved work with them; those that survive render the patch from the last save, not the one playing.

**Fix:** before handing the copy to the worker, fill each hosted device's `state` the way `set_json_of` does; create the hosted instances on the UI thread, or refuse an MCP export while the Set has hosted plug-ins.

### - [ ] 199. At the Edit level an assistant can record from the microphone, which the permission text does not say (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:70`: `edit.arm_track`, `playback.record_arrangement` and `playback.record_session` are offered at level 2, but the Edit text in `LEVELS` lists only tracks, devices, clips, notes, mixing, tempo and key. With Edit and "Ask me" off, an assistant can select an audio track, arm it and record the room into the Set; at Full, `export_audio` can then write it to a file.

**Fix:** hold back arm and record from assistants (`command_level` → None), or give them their own level, and say so in the Allow window and Settings > MCP.

### - [ ] 200. The Allow window describes `file.new` as writing a file, but it replaces the open Set (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:751`: `undo_note` treats every `file.*` command as a file write, so `run_command {id:'file.new'}` is shown as "It writes a file, which Ctrl+Z can't take back". It goes through `request_new` and, unlike the `new_set` tool, does not keep the old Set as an undo step. The person allows what reads as a save and their Set is closed and replaced by an empty one.

**Fix:** give `file.new` the same "It replaces your Set…" note as `new_set` (with the correct undo wording), and keep "writes a file" for `file.save`.

### - [ ] 201. An assistant can still focus the browser search box through `navigate.browser` (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)

`src/command_run.rs:128`: `command_level` holds back `view.search_browser` because it types for the person, but `navigate.browser` (level 1) runs the same `focus_search(ctx)`. At "Play & navigate", an assistant running it while the person plays the computer MIDI keyboard sends their next keystrokes into the search box instead of playing notes.

**Fix:** make `navigate.browser` show the browser without focusing the search field, or hold it back in `command_level` too.

### - [ ] 361. Nothing limits how many devices or notes an assistant adds in one call (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp.rs:300`: `add_track` pushes one device per `effects` entry, `parse_notes` (line 141) takes any number of notes, `set_clip_notes` with mode "add" keeps adding to the clip, and each edit keeps a full copy of the Set for undo (up to 100). In live mode one 1 MB `add_track {effects:["mod_lfo", ... 100k times]}` puts about 100k devices on one track, all built under the engine lock on the UI thread; in `--mcp` mode, 100 `set_clip_notes` add calls of 8 MB each leave 100 undo copies of a growing clip, tens of GB.

**Fix:** cap `effects` (for example 32), notes per call and notes per clip (for example 100k), and refuse a call that goes past a cap; in live mode, also cap devices per track.

### - [ ] 362. A device an assistant adds to a frozen track is lost at Unfreeze (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp.rs:313`: `add_device` and `add_track` check only the track index. A frozen track is an audio track with its devices cleared and its original kept in `frozen`, and Unfreeze puts back `*orig`, dropping whatever was added: the same loss as #282 in the interface (and next to #194). The person freezes track 2, the assistant adds a Room Reverb there and sets it, and Unfreeze later removes it without a word.

**Fix:** refuse `add_device`, `set_device_control`, `reset_device` and `map_modulator` on a track whose `frozen.is_some()`, with an error telling the assistant to unfreeze it first.

### - [ ] 364. `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters (Medium)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp.rs:504`: the control's index `k` is stored with `k as u8`, which wraps (also line 501, and `src/detail.rs:631`). On a VST3 synth with 600 parameters, mapping an LFO to parameter 300 stores 44, so the LFO moves parameter 44 (say the master volume) while the answer says 300.

**Fix:** refuse `k > u8::MAX` with an error, or widen the model's target index.

### - [ ] 365. MCP tools count bars from 1 in `live_state` and from 0 everywhere else (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp_live.rs:1047`: `live_state` gives `bar` and `loop.start_bar` counted from 1 (`floor + 1`), while `transport`, `add_clip` and `set_info` (`src/mcp.rs:221`, `:547`, `:350`) count from 0, and `transport` answers 'moved to bar {b+1}'. At the start of the Set `live_state` says bar 1; `add_clip {bar: 1}` then lands on the second bar.

**Fix:** use one convention for every tool (0-based like the input schemas, or say 1-based in their descriptions and convert).

### - [ ] 366. An MCP export that outlasts the HTTP wait keeps rendering and blocks every later export (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp_live.rs:1496`: `answer_wait` gives up after the 60 s confirmation window plus 30 min 15 s, but the `mcp-export` thread has no time limit and cannot be cancelled. A 20-minute Arrangement with heavy hosted plug-ins rendering for 45 minutes gets a 504 at about 30 minutes, and every retry is refused as 'still rendering' while the first render fills a ~460 MB buffer nobody collects.

**Fix:** give the render a deadline or a cancel flag that `render_until` checks, and answer the export as failed when it is reached.

### - [ ] 367. `set_tempo_key` turns any scale word other than 'minor' into major (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/mcp.rs:281`: "dorian", "Minor " with a space or a typo all become major, with scale highlighting turned on, while a wrong key is refused with an error. `set_tempo_key {scale: "aeolian"}` answers 'key C major'.

**Fix:** trim the value, accept only major or minor, and otherwise return an error such as 'a scale is major or minor'.

### - [ ] 368. Network Sync shows as on with no error when its thread cannot start (Low)

- **Status:** Open
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)

`src/netsync.rs:259`: `NetSync::start` turns a spawn failure into `thread: None` with `.ok()`, leaving `state.error` empty and `port` at 0, so Settings shows it on and the person sees no reason the other copies never sync.

**Fix:** on `Err`, set `state.error` to the spawn error so the setting reports it.

### - [ ] 446. `app.command` answers 'unknown command' for commands that exist but can't run here (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)

`src/control.rs:114`: `run_command` returns false both for unknown ids and for ones with nothing to do (`clip.crop` with no MIDI slot selected, `src/command_run.rs:239`–242; `edit.delete_time` and `edit.consolidate` outside the Arrangement), and the reply sends the script to `app.commands`, where the id is listed.

**Fix:** return an 'unavailable here' error separately from 'unknown id' (check `COMMANDS` first).
