# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(51).md`](../ISSUES(51).md).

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

### - [ ] 652. With no saved plug-in list, the first listing loads every plug-in binary on the interface thread, and a hanging plug-in hangs every launch (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed (the rest):** 2026-12-20 21:45 UTC, on top of commit `ba656905`. A plug-in that hangs (or crashes AbleCraft) while a scan loads it is left out from the next run on, so the scans end and the list is saved. Both vendored hosts gained two small hooks, marked as AbleCraft additions: `set_skipped` (bundles every scan leaves out, in `registry::scan_paths`, which `scan`, `rescan`, `instantiate` and `plugin_info` all go through) and `set_load_watch` (told each bundle just before it loads, and when the scan is through). AbleCraft's watch (`plugins::guard_scans`, installed with the first hosting call) writes the bundle's path to `plugin-scan-clap.loading` / `plugin-scan-vst3.loading` in its folder before each load and removes the note when the scan is through; AbleCraft's own one-by-one VST3 loading in `scan_hosted` notes and skips the same way. At the next start, before any scan, a note still there names a bundle a scan never came back from: it goes on `plugin-skip.json` (logged), and every scan leaves it out. Rescan clears the list, to try them again.
- **To verify (the rest):** `plugins::tests::a_plug_in_that_hung_a_scan_is_left_out_next_time`: notes left by a scan that loaded A and never came back from B: the next run leaves B out (and the run after), both hosts' scans skip B and still load A, telling the watch, and Rescan clears it. Fails with the note not read at start (`take_hung` returns nothing) and with the skip taken out of the VST3 host's `scan_paths` (B loads). By hand, if wanted: a plug-in that hangs in its entry point, a fresh start (no `plugin-list.json`): the first start's scan hangs on its thread; the second start's scan leaves it out and the browser lists the rest.
- **Fixed in part:** 2026-12-18 08:26 UTC, on top of commit `5d50bf8f`. `plugins::list` no longer scans in the frame: with no saved list it starts the first scan once on a thread of its own (`list_in`) and returns an empty list until it ends; the browser and Settings say "Looking for CLAP and VST3 plug-ins..." and repaint until then, and `missing::plugins_not_installed` reports nothing while it runs (rather than every hosted plug-in as missing). A plug-in that hangs while loading no longer freezes the window or a launch.
- **Still open:** that hanging plug-in still keeps the scan from ending, so no list is saved or shown, and the next start scans (and hangs, on its thread) again. Skipping a bundle that hung last time needs the scan done bundle by bundle with a marker saved before each load; the hosts' own `scan()` (vendored `soundcraft-vst3-host` / `soundcraft-clap-host`) loads every bundle in one call, and `plugin_info`/`instantiate` scan through it too.
- **To verify (the fixed part):** `plugins::tests::the_first_scan_never_holds_up_the_window`: with a scan that hangs until let go, five calls return an empty list at once, one scan runs, and its list is served once it ends. The builder saw it fail with the scan run in place (held up 4 s).

`src/plugins.rs:349`: `list()` falls back to `scan_hosted(false)`, against its own comment ("never loading a plug-in binary just to list them"), and runs from the browser, `missing.rs` and `model.rs` during a frame. The list is saved only after the whole scan, so a plug-in that hangs while loading means nothing is ever saved. Example: a fresh install (or plugin-list.json deleted) and one VST3 that hangs in its entry point: opening the browser calls `load_bundle`, which never returns; the window freezes, and every later start freezes the same way.

**Fix:** Run the first scan on a worker thread and return an empty list until it is done; save progress or skip a bundle that hung last time.
