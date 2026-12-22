# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(50).md`](../ISSUES(50).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)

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

### - [ ] 803. A Network Sync packet from any internet address still changes the tempo and starts or stops the transport (#26 again; #766's fix covers only learn) (Medium)

- **Status:** Open
- **Found:** 2026-12-22 10:10 UTC, commit `e8076dc4` (Cycle 4 medium review, part 2)

`src/netsync.rs:446`: In `run`, `learn()` returns early for a sender outside the local network, but `lock().take(&p)` still runs for that packet, and the `bye` branch removes a peer by id whatever the sender. One forged packet from the internet (tempo 33, a higher stamp, run=false) switches a listening copy to 33 BPM and, with Start/Stop Sync on, stops it; a copy still joining takes the forged stamp up to MAX_STAMP; a forged `bye` with a real peer's id drops that peer. `a_public_sender_adds_no_peer_and_no_gossip` covers only `learn`. Found again after #26's fix: held back from the next fix run.

**Fix:** Skip the whole packet (`take` and `bye` too) when `from` is not a local address, with the same `local_ip` check `learn` uses.
