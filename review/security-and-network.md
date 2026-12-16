# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(44).md`](../ISSUES(44).md).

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

### - [x] 364. `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `map_modulator` refuses a control past the 256th; the Device View's modulator and lane menus list the first 256.
- **Note:** 2026-12-09 18:03 UTC. Needs a hosted plug-in with more than 256 controls: built-in devices have fewer, and a hosted plug-in's list comes only from loading it.
- **Note:** 2026-12-12 UTC. The MCP half is verified: test `mcp::tests::a_modulator_maps_only_the_first_256_controls` (a stand-in hosted plug-in with 300 controls, through the test-only `plugins::STAND_IN`) is refused at control 300 and maps control 256 as 255; it fails with the `k > u8::MAX` check taken out. Still only read: the Device View's modulator and lane menus listing the first 256.

`src/mcp.rs:504`: the control's index `k` is stored with `k as u8`, which wraps (also line 501, and `src/detail.rs:631`). On a VST3 synth with 600 parameters, mapping an LFO to parameter 300 stores 44, so the LFO moves parameter 44 (say the master volume) while the answer says 300.

**Fix:** refuse `k > u8::MAX` with an error, or widen the model's target index.

### - [x] 368. Network Sync shows as on with no error when its thread cannot start (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. A failed thread start is reported in `state.error`.

`src/netsync.rs:259`: `NetSync::start` turns a spawn failure into `thread: None` with `.ok()`, leaving `state.error` empty and `port` at 0, so Settings shows it on and the person sees no reason the other copies never sync.

**Fix:** on `Err`, set `state.error` to the spawn error so the setting reports it.

