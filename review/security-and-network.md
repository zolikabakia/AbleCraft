# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 911. An MCP change can still run after the assistant was told the call timed out (504), so a retry runs it twice (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 04:06 UTC. As the Fix line: `McpRequest` carries its arrival time; one rule, `http_deadline(msg)` (answer_wait + 15 s), is what the HTTP side waits and what the app checks - the intake (now `App::mcp_take`) answers a request past it as timed out and changes nothing, and a change waiting for Allow is timed from its arrival, not from when the app took it (src/mcp_live.rs).
- **To verify:** `mcp_live::wait_tests::a_request_past_its_deadline_changes_nothing` (a request taken a second past its HTTP deadline adds no track and answers 'did not answer in time'; one in time runs; a waiting one's Allow clock starts at its arrival; each part fails with its check off).

`src/mcp_live.rs:470`: The HTTP thread waits answer_wait()+15 s from queueing; the app's 60 s Allow timeout (`McpPending.at`) and the run start only when mcp_logic takes the request off `rx`. With the UI thread 20 s late and Allow clicked at 58 s, the client got 504 at 75 s but the track is still added; its retry adds a second.

**Fix:** Put the arrival time (or a deadline) in McpRequest; refuse requests whose HTTP wait has passed, and measure the pending timeout from that time. Test: a request taken after its deadline changes nothing and answers 'timed out'.
