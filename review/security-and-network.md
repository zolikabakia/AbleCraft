# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(60).md`](../ISSUES(60).md).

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

### - [x] 1922. The words an assistant is given when it connects still say the person can undo with Ctrl+Z, also on a Mac (#1904 covers what the person sees) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 14:04 UTC, commit `a2ba36de2` (Validation of the fixes of 2027-01-02)
- **Fixed:** 2027-01-02 14:52 UTC. The greeting names the keys of the person's computer (`commands::in_text`). It is the only text in src/mcp.rs that names keys; those in src/mcp_live.rs went through it already
- **To verify:** `mcp::tests::edits_take_only_what_they_need`, which reads the greeting as on a Mac and fails with Ctrl+Z written out

`src/mcp.rs:908`: Example: On a Mac an assistant tells the person to press Ctrl+Z.

**Fix:** Send them through `commands::in_text`.
