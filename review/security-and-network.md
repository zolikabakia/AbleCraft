# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(133).md`](../ISSUES(133).md).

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

### - [x] 1732. The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 22:59 UTC, commit `24f7a6c8f` (Check of the CraftLibs update)
- **Fixed:** 2027-01-01 12:28 UTC. No fault in the program: every spelling of this computer's own address was already let in and every other refused. The test now says so, with 127.x.x.x, ::1 written out and near misses.
- **To verify:** `mcp_live::tests::only_this_computer_names_pass`

`src/mcp_live.rs:329`: The assistant server now accepts Host and Origin names it refused before: any 127.x.x.x and the long spelling of ::1. The commit names the 127.x.x.x part, not the IPv6 one, and no test holds either. Every such request still needs the token, and the server still listens on 127.0.0.1 only, so I found no way in through it. Example: Raw requests with the right token, old program against one built from 24f7a6c8f: Host 127.0.0.2, 127.0.0.2:PORT, 127.255.255.254:PORT, [0:0:0:0:0:0:0:1]:PORT and Origin http://127.0.0.2:PORT, http://127.9.9.9, http://[0:0:0:0:0:0:0:1] gave 403 before and 200 now. The other 89 cases answered the same.

**Fix:** Check for the three old names before calling host_matches_loopback, or keep it and hold the wider set in only_this_computer_names_pass.
