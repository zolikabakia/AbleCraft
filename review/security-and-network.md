# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(124).md`](../ISSUES(124).md).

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

### - [x] 1428. A script can crash AbleCraft, and unsaved work is lost (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:04 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. The error's text is cut to 16 KB first, and its places are taken off in a loop
- **To verify:** `script::tests::a_huge_error_is_only_an_error` (a million places, on a small stack)

`src/script.rs:407`: When a script fails, `script_line` calls itself once for every "script:N:" at the start of the error text, and nothing limits how many there are, so a long run of them overflows the stack. An assistant's script can do it too. Example: Run `error(string.rep("script:1:", 2000000))` in the Script window or through script_run. The 18 MB text fits in the script's 64 MB memory limit. `error_of` then goes two million calls deep on the window's thread, and the whole program ends with a stack overflow.

**Fix:** Strip the prefixes in a loop, and cut the error text to a fixed length first.

### - [x] 1429. An assistant's `select` with only a scene doesn't really pick the scene (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:04 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. `select` picks the scene through `pick_scene`, which lets go of the clip, the clips picked with it, the time selection and the locator (also on a click), shows the Session View, and makes Delete mean it. Duplicate with a scene picked copied the selected track: it copies the scene (new: `duplicate_scene`, also in the scene's menu). A track selected lets go of a scene picked before
- **To verify:** `mcp_live::tests::an_assistants_scene_is_what_delete_takes` (select, then run_command, after each kind of pick)

`src/mcp_live.rs:1399`: It sets `sel_scene` and leaves the picked clip, the multi-picks, the time selection and the locator, because the clearing below runs only when a track is given. `picked_scene()` needs no clip to be picked, so the scene isn't used at all while one is. Example: A clip is selected (or a time range in the Arrangement). The assistant calls select {scene: 3}, is told it is selected, then runs edit.delete or edit.duplicate. The old clip or time range is deleted or duplicated, not scene 3.

**Fix:** Call `pick_scene(sc)` and clear `arr_sel`, the multi-picks and `sel_locator` for a scene too.

### - [x] 1430. The `launch` tool's "clip" action says "Launched ..." when nothing starts, or when the clip stops (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:04 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. A deactivated clip is refused with the reason; a Toggle clip that plays is said to stop (`Rt::toggles_off`, which `launch` uses too)
- **To verify:** `mcp_live::tests::launch_says_what_it_does`

`src/mcp_live.rs:1298`: It only checks that the slot holds a clip, but `engine.launch` silently returns for a deactivated clip and queues a stop for a Toggle-mode clip that is already playing. Example: Deactivate a session clip (key 0), then an assistant calls launch {action: clip, track, scene}. It is told the clip was launched, but there is silence. With a playing Toggle clip, the reply says launched and the clip stops.

**Fix:** Refuse a deactivated clip with a reason, and say "stopping" when a Toggle clip is being stopped.

### - [x] 1431. One message with a huge JSON-RPC batch can freeze the window and use a lot of memory (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 04:04 UTC, commit `4585f069` (Cycle 17 medium review)
- **Fixed:** 2026-12-31 05:03 UTC. A batch holds at most 100 messages (refused before the Allow window or anything else reads it), and every request counts toward the per-minute limit; connecting is never refused
- **To verify:** `mcp_live::tests::a_huge_batch_is_refused`

`src/mcp_live.rs:1638`: Only tools/call counts toward the requests-a-minute limit, and a batch has no cap on its number of messages, though every one is answered on the window's thread. The sender needs the token. Example: A faulty or hostile client with the token posts a 1 MB batch of about 20,000 `tools/list` requests. AbleCraft builds the whole tool list 20,000 times in one frame: hundreds of MB, and the window doesn't answer meanwhile.

**Fix:** Cap the messages in a batch (for example 100) and count every request toward the limit.
