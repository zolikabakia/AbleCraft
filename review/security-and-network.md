# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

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

### - [x] 971. An assistant's `select` of one clip leaves the person's time selection and picks, so a following delete or duplicate hits those (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-23 14:44 UTC. An assistant's `select` of a track or clip lets go of the time selection, the clips picked with another and the picked locator, as a click on it does (the `select` tool in src/mcp_live.rs).
- **To verify:** `mcp_live::wait_tests::an_assistants_select_lets_go_of_the_time_selection` (a time selection over two tracks, MCP select of one Arrangement clip, then Delete: only that clip goes; checked to fail, both tracks emptied, without the fix).

`src/mcp_live.rs:1344`: `select` sets only track and clip; `arr_sel`, `sel.multi` and the picked locator stay. `delete_selection` uses `delete_arr_range()` first, so a leftover time range is deleted instead of the selected clip.

**Fix:** When `select` picks a track or clip, clear `arr_sel`, `sel.multi` and `sel_locator` (as a click on that clip does). Test: a time selection, then MCP select + edit.delete: only the selected clip goes.
