# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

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

### - [ ] 737. Rescan Plug-Ins loads every plug-in on the interface thread, the known hanging one too, so it can freeze AbleCraft for good (#652 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (it is #652's bug again (plug-in binaries loaded on the interface thread), through Rescan), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/plugins.rs:341`: `scan_hosted(true)` runs inside the Settings frame (dialogs.rs:806 and :820): it clears the skip list of bundles that hung a scan (`scan_guard::forget`, `set_skipped(vec![])`), then loads every bundle on the UI thread, the hanging one included. It also ignores `LIST.scanning`, so a rescan during the first background scan fights it for the hosts' registry lock (the #708 wait). Example: a plug-in hung the first scan and was skipped; the person clicks Rescan; the hanging bundle loads on the UI thread and the window never answers again.

**Fix:** Run the rescan on a background thread through the same `LIST.scanning` flag as `list_in`, and make `create`/`info` wait while it runs.
- **Re-checked:** 2026-12-21 03:50 UTC, cycle 3 review: still present, and one more effect: if the first-start scan thread from `list_in` (#652's fix) is still running, Rescan waits on the hosts' registry lock, and when that thread ends it overwrites `LIST.list` with its older result. Still held back.

### - [ ] 739. Quitting during the first plug-in scan leaves the bundle being loaded on the skip list for good (#652's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#652's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/plugins.rs:191`: `scan_guard::note` writes the bundle being loaded to `plugin-scan-*.loading`, and only `note(None)` at the end of the scan removes it. If AbleCraft quits during the first scan (in the background, can take minutes; `finish_without_teardown` ends the process at once), the marker stays and the next start's `take_hung` treats the bundle as one that hung, leaving it out of every scan until Rescan. Example: quit while the first scan loads 'Vital.vst3'; next start, Vital is logged as 'never finished loading' and is missing from the browser.

**Fix:** Remove the markers on an orderly exit (in `finish`/`shutdown_hosting`), or record the run that wrote the marker and skip only bundles whose scan wasn't ended by a normal quit.

### - [ ] 741. Commands that did nothing are still reported as done to assistants and the control channel (#496 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (it is #496's bug again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/command_run.rs:50`: In `run_command_at`, `did` starts true and only a few branches (ungroup, freeze, fade, launch_selected, file.save) set it false, so `edit.undo` with nothing to undo, `edit.copy`/`cut`/`duplicate`/`delete` with nothing selected, `edit.consolidate` and others answer 'Ran ...' and `ok`, against the function's own contract (#496: Some(false) when there was nothing to act on). Example: `edit.duplicate` with nothing selected: 'Ran Duplicate (edit.duplicate).'

**Fix:** Have these helpers return whether they acted and pass that into `did`; a test per command family with nothing to act on.
