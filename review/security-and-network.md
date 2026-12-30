# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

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

### - [x] 1075. A trial run of a script can change the person's state, although it needs only the Read only level and is never asked about (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** What the finding names is put back (the test fails without the swap of the captured notes, the Snap, the insert marker or the engine position), but one field its commands write is still missed: `App::clip_pool` (src/app.rs:319, new with #1158). A trial run with app.command("edit.copy") changed the kept grooves of the clip the person copied (seen in a temporary test), so its paste in another Set loses its groove. To fix: swap `clip_pool` in `scriptview::Ctx` too.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. A script's commands work on a copy of everything they read or write besides the Set (`scriptview::Ctx`): also the captured notes, the Arrangement's grid and Snap, the insert marker, the clip's source, the header picks, the detail view, the notice; `set_position` leaves the engine alone meanwhile (`on_script_copy`). 2026-12-30 16:56 UTC: The clipboard's Groove Pool (`clip_pool`) is on the script's copy too.
- **To verify:** `scriptview::tests::a_trial_run_leaves_the_persons_state_alone`

`src/mcp_live.rs:111`: `call_level` returns 0 for it, but `with_script_ctx` (src/scriptview.rs) swaps only some of the App's fields before running Edit-level commands. `create.capture_midi` empties `capture_buf`, `options.quantization_on` flips `arr_snap`, and the quantization steps change `arr_adapt` / `arr_fixed`; none of these is put back. Example: The person plays a phrase, meaning to use Capture MIDI. A script containing `app.command('create.capture_midi')` is trial-run, or run for real and then fails. The output says nothing was changed, but the captured notes are gone and Capture MIDI finds nothing. In the Arrangement, `app.command('options.quantization_on')` in a trial run turns off the person's Snap.

Also found by the review of part 6a (`src/app.rs:5390`): Commands run by a script change the person's live state, even in a Trial Run or a run that fails. `with_script_ctx` (src/scriptview.rs) swaps the Set and selection but not `start_marker` and the engine position, `capture_buf`, `head_sel_at`, `sel_more` or `clip_src`, which paste, Capture MIDI, delete and copy write to. Fix: save and restore those fields around the call, and leave the engine's position alone while working on the copy. Example: During playback, a Trial Run calls `app.command("edit.paste")` in the Arrangement: the transport jumps and the insert marker moves. One that runs `create.capture_midi` empties the capture buffer, so a played take is lost although "nothing was changed".

Also found by the review of part 6b (`src/scriptview.rs:360`): A Trial Run, a failed script or a stopped one can still change things outside the Set, and can lose the person's captured notes. `with_script_ctx` swaps only the song, selection, view and clipboard, but the commands it runs also write other App fields: `create.capture_midi` empties `capture_buf`, and the quantization commands change the Arrangement grid and `arr_snap`. Fix: save and restore every App field these commands touch (at least `capture_buf`, the grid, snap and detail state), or refuse those commands in scripts. Example: The person plays an idea with Record off, then runs `app.command('create.capture_midi')` as a Trial Run. The output says nothing was changed, but `std::mem::take(&mut self.capture_buf)` has emptied the buffer, so a real Capture MIDI afterwards finds nothing. An assistant at Read only can cause this too, because trial runs are allowed there. In the Arrangement, a trial of `options.quantization_on` leaves Snap switched.

**Fix:** Save and restore those fields too (also `clip_src`), or refuse these commands in scripts.

### - [x] 1076. A script call with a misspelt or missing setting is accepted, and `set_clip_notes` then erases the clip's notes (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The fix works (a temporary test ran the misspelt set_clip_notes as a script and select with track "1" over MCP, and it failed without the check), but the named test calls `checked_args` itself: without the call in src/scriptview.rs the misspelt script erases the notes again and the whole suite passes. To fix: test it through a script run and through `mcp_handle`.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. One check of the settings against the tool's listing (`mcp::checked_args`, craft-libs' `check_arguments`) for scripts, the live tools and exports, which didn't pass through the server's own; an empty Luau table counts as an empty list. `parse_notes` refuses a `notes` that isn't a list, and a note with an unknown setting. 2026-12-30 16:56 UTC: Tests through a script run and through `mcp_handle`.
- **To verify:** `mcp::tests::misspelt_settings_are_refused`, `scriptview::tests::a_misspelt_setting_stops_the_script`, `mcp_live::tests::a_live_tool_refuses_a_misspelt_setting`

`src/mcp.rs:189`: Over MCP the server checks arguments against the tool's schema first, but scripts call `Studio::run` directly (src/scriptview.rs `script_call`), and `parse_notes` treats missing or non-array `notes` as an empty list. The live tools (`select`, `launch`, `script_run`...) skip the same check over MCP, because `mcp_live_tool` answers before the server sees the call. Example: `app.set_clip_notes{track = 0, clip = 0, note = {...}}` (a typo for `notes`) clears every note in the clip and reports "Wrote 0 notes". `app.set_mix{track = 0, volume = -6}` changes nothing but is listed as a change. Over MCP, `select {"track": "1"}` answers "Selected" without selecting track 1.

**Fix:** Run `check_arguments` with the tool list on both paths (accepting an empty Luau table as an empty array), and make `parse_notes` refuse a `notes` that isn't an array.

### - [x] 1080. On Linux, the assistant setup copied from Settings > MCP stops working when AbleCraft runs from its AppImage (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The fix works (a temporary test with APPIMAGE set found it in the setup text), but nothing tests that `mcp_client_config` uses the helper: with `current_exe()` back there (src/mcp_live.rs:1911), the bug itself, the whole suite passes. To fix: let `mcp_client_config` take the program file, or test its text with the AppImage named.
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. One shared helper, `desktop::program_file`, names the AppImage itself when AbleCraft runs from one; the assistant setup and the app-menu entry both use it. 2026-12-30 16:56 UTC: A test of the setup text itself, in a run of the tests with `APPIMAGE` set.
- **To verify:** `desktop::program_file_tests::an_appimage_is_named_not_its_mount`, `mcp_live::tests::the_assistants_setup_names_the_appimage`

`src/mcp_live.rs:1885`: `mcp_client_config` names `current_exe()`, which inside an AppImage is a path in a temporary mount that goes away when AbleCraft closes. `src/desktop.rs` already uses the `APPIMAGE` variable for this reason, but this place doesn't. Example: A person runs the released `.AppImage`, copies the MCP setup into their assistant and later restarts AbleCraft. The command in the setup points into the old mount folder, which no longer exists, so the assistant can't start `--mcp-stdio` and never connects.

**Fix:** Use `APPIMAGE` when it is set, else `current_exe()`, through one shared helper.
