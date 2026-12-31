# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(75).md`](../ISSUES(75).md).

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

### - [ ] 1588. With Start/Stop Sync on, a copy that is only joining a Network Sync session can start playing by itself (Medium)

- **Status:** Open
- **Found:** 2026-12-31 20:32 UTC, commit `5d937348` (Cycle 19 medium review)

`src/netsync.rs:279`: `take` ends the "fresh" state on the first packet from any copy, including another newcomer, so the running session's older start is then treated as a live one. Example: A is playing with run stamp 5. B and C are opened at about the same time with Start/Stop Sync on. C hears newcomer B first, which clears `fresh`, then hears A's packet with a newer run stamp. `run_events` goes up and C starts playing, although joining is meant to note the session's state without acting on it.

**Fix:** For the transport, keep the joining state until a copy that already is the session (stamp 1 or more) has been heard or the join window has passed.
