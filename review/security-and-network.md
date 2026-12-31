# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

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

### - [ ] 1340. An assistant's open_set that fails still ends the recording the person is making. mcp_one_call calls finish_recording() as soon as the tool is named new_set, load_demo or open_set, before the server has checked that the file exists or can be read (Medium)

- **Status:** Open
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)

`src/mcp_live.rs:1787`: Example: The person is recording a take, MCP is at Full, and an assistant calls open_set {"path": "typo.ablecraft"}. finish_recording() stops the transport and places the cut-off take. The tool then answers "there is no ...typo.ablecraft". No Set was replaced, but the performance was cut short.

**Fix:** For open_set, load and check the file first, and finish the recording only once the replacement Set is ready.

### - [ ] 1341. After a time signature change, every MCP bar number is wrong: assistants place clips, move the playhead and read positions at other bars than the ruler shows. apply_transport and live_state (lines 1261-1265), and in src/mcp.rs info (335, 349-352), add_clip (510-528) and set_clip_notes (752), all use the first signature's bar_len() and ignore sig_changes (Medium)

- **Status:** Open
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)

`src/mcp_live.rs:1855`: It is the same mistake as #1320, whose write-up names only the control bar. Example: A Set in 4/4 changes to 3/4 at beat 4. The ruler's bar index 2 starts at beat 7. transport {"bar": 2} moves to beat 8, and add_clip {"bar": 2} puts the clip at beat 8, one beat off the bar line. With the playhead at beat 7, live_state reports bar 1, beat 4.

**Fix:** Convert between bars and beats through Song::bar_info and an inverse of it, and work out lengths in bars from the signature in force there.

### - [ ] 1342. set_info tells an assistant that a Set in any scale other than Minor is "major". info() writes minor for scale index 1 and major for everything else, but SCALES also has Dorian, Phrygian, Harmonic Minor, the pentatonics and more (Medium)

- **Status:** Open
- **Found:** 2026-12-31 00:23 UTC, commit `f6caacae` (Cycle 16 medium review)

`src/mcp.rs:361`: The set_tempo_key reply at line 422 does the same. Example: The person's Set is in D Phrygian. An assistant or script reads set_info, gets key D, scale major, and writes a part with F# and C#, which clashes with the song. set_tempo_key {"tempo": 100} on the same Set also answers "key D major".

**Fix:** Report Song::scale_name() in both places.
