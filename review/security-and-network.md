# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(74).md`](../ISSUES(74).md).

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

### - [x] 738. An assistant with only Edit permission can write audio files through Freeze, Bounce and Consolidate (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:10 UTC, on top of commit 2a9b578a. The actions that render audio to a file - Consolidate, Freeze Track, Bounce to New Track, Paste Bounced Audio (mcp_live::RENDERS_FILES) - need Full permission when an assistant runs them, not Edit; the Full level's text names them, and the Allow window says they write a file Ctrl+Z can't take back. (The render itself still runs on the window's thread, as it does for the person.)
- **To verify:** mcp_live::tests::rendering_to_a_file_needs_full_permission (fails without the fix: edit.consolidate runs at Edit level)

`src/mcp_live.rs:87`: `command_level` gives every `edit.*` id level 2, so `run_command` with `edit.freeze_track`, `edit.bounce` (and likely `edit.consolidate`) runs at Edit level; these render WAV files into the Set's Samples/Frozen folder or AbleCraft's Frozen folder (app.rs:4958-4973). LEVELS says only Full may write files, and only inside the MCP folder; `undo_note` still says 'It can be undone with Ctrl+Z', which doesn't remove the files; the render also runs on the UI thread. Example: permission Edit, `select` a track, `run_command {id: "edit.freeze_track"}`: WAVs land in the person's project folder.

**Fix:** Give the commands that render to disk level 3 (or hold them back), and treat them as file writes in `undo_note`; a test that Edit level can't run them.

### - [ ] 739. Quitting during the first plug-in scan leaves the bundle being loaded on the skip list for good (#652's fix brought it) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (#652's fix brought it), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/plugins.rs:191`: `scan_guard::note` writes the bundle being loaded to `plugin-scan-*.loading`, and only `note(None)` at the end of the scan removes it. If AbleCraft quits during the first scan (in the background, can take minutes; `finish_without_teardown` ends the process at once), the marker stays and the next start's `take_hung` treats the bundle as one that hung, leaving it out of every scan until Rescan. Example: quit while the first scan loads 'Vital.vst3'; next start, Vital is logged as 'never finished loading' and is missing from the browser.

**Fix:** Remove the markers on an orderly exit (in `finish`/`shutdown_hosting`), or record the run that wrote the marker and skip only bundles whose scan wasn't ended by a normal quit.

### - [x] 740. An assistant's set_clip_notes with bars on an Arrangement clip changes the clip but not how long it plays (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Fixed:** 2026-12-21 00:16 UTC, on top of commit 6b5f693b. set_clip_notes with bars on an Arrangement clip also sets the clip's span there (the bars, less its start offset when it doesn't loop, held to the Arrangement's end) and clears or cuts what it then covers, as add_clip does; the answer says how many bars it plays there and what it replaced or cut
- **To verify:** mcp::tests::set_clip_notes_bars_reach_the_arrangement (fails without the fix: the clip still plays 1 bar in the Arrangement)

`src/mcp.rs:595`: Only `c.length` is set; the `ArrClip.len` holding the clip in the Arrangement stays, so notes past the old end are never heard and a shorter length loops inside the old span, while the tool reports success. Example: Arrangement clip 0 is 1 bar; `set_clip_notes {track:0, clip:0, bars:4, notes:[beats 4-15]}` answers 'Wrote ...' but only the first bar plays.

**Fix:** For the `(None, Some(k))` case also update `t.arrangement[k].len` (clearing or cutting what it then overlaps, as add_clip does), or say in the answer that the Arrangement length is unchanged.

### - [ ] 741. Commands that did nothing are still reported as done to assistants and the control channel (#496 again) (Medium)

- **Status:** Open (held back: came back after a fix)
- **Found:** 2026-12-20 23:05 UTC, commit `d97d47b1` (medium review of part 2, cycle 2, files as they stand)
- **Held back:** 2026-12-20 UTC. It came back after a fix (it is #496's bug again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

`src/command_run.rs:50`: In `run_command_at`, `did` starts true and only a few branches (ungroup, freeze, fade, launch_selected, file.save) set it false, so `edit.undo` with nothing to undo, `edit.copy`/`cut`/`duplicate`/`delete` with nothing selected, `edit.consolidate` and others answer 'Ran ...' and `ok`, against the function's own contract (#496: Some(false) when there was nothing to act on). Example: `edit.duplicate` with nothing selected: 'Ran Duplicate (edit.duplicate).'

**Fix:** Have these helpers return whether they acted and pass that into `did`; a test per command family with nothing to act on.
