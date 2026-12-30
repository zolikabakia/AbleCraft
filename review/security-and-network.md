# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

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

### - [x] 1073. A script can crash AbleCraft with a native stack overflow, losing unsaved work (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `Engine::resume` answers a call whose settings can't go to AbleCraft in a loop (`resume_once`), not by calling itself: each counts toward the most calls, and one slice end holds for the whole loop.
- **To verify:** `script::tests::refused_calls_dont_use_up_the_stack` (on a 1 MB stack)

`src/script.rs:261`: When a call's arguments can't be converted, `resume` calls itself instead of looping. That refused call isn't counted in `calls`, and every nested `resume` sets a fresh `slice_end`, so neither the call limit nor the slice ends the recursion. Example: The script `while true do pcall(app.set_mix, {track = print}) end` runs. Each pass has its value refused and nests one more Rust frame. Thousands of passes run in far less than the 10 s budget, the main thread's stack overflows and the process aborts. Until then the window is frozen, because no slice ever ends.

**Fix:** Turn the refusal into a loop inside `resume`, count refused calls toward `limits.calls`, and keep one slice end for the whole loop.

### - [x] 1074. A small script can make AbleCraft use up all the computer's memory, despite the 64 MB script limit (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. A call's settings may hold at most 4 MB of text, keys included, counted before each string is copied out of Luau (`Size::text`). A track or clip name given by an assistant or a script is at most 256 characters on every tool (`given_name`), so many calls can't fill memory with names either.
- **To verify:** `script::tests::a_calls_text_is_limited`, `mcp::tests::misspelt_settings_are_refused` (the name)

`src/script.rs:409`: `from_lua` copies a Luau string into a new Rust `String` every time the string is referenced, and only the number of nodes is limited (2,000,000), not the bytes. The Rust side is outside Luau's memory limit and its interrupt. Example: `local s = string.rep('x', 1e6); local t = {}; for i = 1, 100000 do t[i] = s end; app.set_mix{track = 0, x = t}` holds about 2 MB in Luau, but `from_lua` tries to allocate about 100 GB. The allocation fails, the process aborts and the unsaved Set is lost.

**Fix:** Keep a running byte total for strings and keys in `from_lua`, and refuse the arguments past a few MB.

### - [x] 1075. A trial run of a script can change the person's state, although it needs only the Read only level and is never asked about (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. A script's commands work on a copy of everything they read or write besides the Set (`scriptview::Ctx`): also the captured notes, the Arrangement's grid and Snap, the insert marker, the clip's source, the header picks, the detail view, the notice; `set_position` leaves the engine alone meanwhile (`on_script_copy`).
- **To verify:** `scriptview::tests::a_trial_run_leaves_the_persons_state_alone`

`src/mcp_live.rs:111`: `call_level` returns 0 for it, but `with_script_ctx` (src/scriptview.rs) swaps only some of the App's fields before running Edit-level commands. `create.capture_midi` empties `capture_buf`, `options.quantization_on` flips `arr_snap`, and the quantization steps change `arr_adapt` / `arr_fixed`; none of these is put back. Example: The person plays a phrase, meaning to use Capture MIDI. A script containing `app.command('create.capture_midi')` is trial-run, or run for real and then fails. The output says nothing was changed, but the captured notes are gone and Capture MIDI finds nothing. In the Arrangement, `app.command('options.quantization_on')` in a trial run turns off the person's Snap.

Also found by the review of part 6a (`src/app.rs:5390`): Commands run by a script change the person's live state, even in a Trial Run or a run that fails. `with_script_ctx` (src/scriptview.rs) swaps the Set and selection but not `start_marker` and the engine position, `capture_buf`, `head_sel_at`, `sel_more` or `clip_src`, which paste, Capture MIDI, delete and copy write to. Fix: save and restore those fields around the call, and leave the engine's position alone while working on the copy. Example: During playback, a Trial Run calls `app.command("edit.paste")` in the Arrangement: the transport jumps and the insert marker moves. One that runs `create.capture_midi` empties the capture buffer, so a played take is lost although "nothing was changed".

Also found by the review of part 6b (`src/scriptview.rs:360`): A Trial Run, a failed script or a stopped one can still change things outside the Set, and can lose the person's captured notes. `with_script_ctx` swaps only the song, selection, view and clipboard, but the commands it runs also write other App fields: `create.capture_midi` empties `capture_buf`, and the quantization commands change the Arrangement grid and `arr_snap`. Fix: save and restore every App field these commands touch (at least `capture_buf`, the grid, snap and detail state), or refuse those commands in scripts. Example: The person plays an idea with Record off, then runs `app.command('create.capture_midi')` as a Trial Run. The output says nothing was changed, but `std::mem::take(&mut self.capture_buf)` has emptied the buffer, so a real Capture MIDI afterwards finds nothing. An assistant at Read only can cause this too, because trial runs are allowed there. In the Arrangement, a trial of `options.quantization_on` leaves Snap switched.

**Fix:** Save and restore those fields too (also `clip_src`), or refuse these commands in scripts.

### - [x] 1076. A script call with a misspelt or missing setting is accepted, and `set_clip_notes` then erases the clip's notes (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. One check of the settings against the tool's listing (`mcp::checked_args`, craft-libs' `check_arguments`) for scripts, the live tools and exports, which didn't pass through the server's own; an empty Luau table counts as an empty list. `parse_notes` refuses a `notes` that isn't a list, and a note with an unknown setting.
- **To verify:** `mcp::tests::misspelt_settings_are_refused`

`src/mcp.rs:189`: Over MCP the server checks arguments against the tool's schema first, but scripts call `Studio::run` directly (src/scriptview.rs `script_call`), and `parse_notes` treats missing or non-array `notes` as an empty list. The live tools (`select`, `launch`, `script_run`...) skip the same check over MCP, because `mcp_live_tool` answers before the server sees the call. Example: `app.set_clip_notes{track = 0, clip = 0, note = {...}}` (a typo for `notes`) clears every note in the clip and reports "Wrote 0 notes". `app.set_mix{track = 0, volume = -6}` changes nothing but is listed as a change. Over MCP, `select {"track": "1"}` answers "Selected" without selecting track 1.

**Fix:** Run `check_arguments` with the tool list on both paths (accepting an empty Luau table as an empty array), and make `parse_notes` refuse a `notes` that isn't an array.

### - [x] 1077. An unknown `mode` silently does the more destructive thing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `mode`, `kind` and `which` list their words as an `enum` in the tool schemas (`choice`), so any other word is refused with the choices, over MCP and in scripts.
- **To verify:** `mcp::tests::misspelt_settings_are_refused`

`src/mcp.rs:700`: `set_clip_notes` replaces all notes for any mode other than "add". `script_run` runs for real for any mode other than "trial" (`is_trial` in src/scriptview.rs). `add_track` makes a MIDI track for any `kind` other than exactly "audio". Example: An assistant sends `set_clip_notes` with `mode: "append"` and two notes: the clip's existing notes are wiped and only the two remain. An assistant sends `script_run` with `mode: "dry_run"`, expecting a preview: the script edits the open Set.

**Fix:** Refuse unknown values with an error naming the valid ones, and list them as an `enum` in the tool schemas.

### - [x] 1078. A script can freeze the window for up to 10 seconds, and Stop can't be clicked (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. The interrupt remembers when it first asked a slice to pause: asked again 250 ms later the script is somewhere Luau can't pause (a sort comparison, a gsub function, a metamethod) and is ended with an error saying so.
- **To verify:** `script::tests::a_loop_that_cant_pause_gives_the_window_back`

`src/script.rs:201`: The interrupt asks for `VmState::Yield` when the slice is used up, but mlua ignores a yield where the coroutine isn't yieldable: inside a `table.sort` comparison, a `string.gsub` callback or a metamethod. The script then runs on until the time limit. Example: `table.sort({2, 1}, function(a, b) while true do end end)` is run. The interrupt asks to yield every 12 ms and is ignored, so AbleCraft's window doesn't redraw or take clicks until the 10 s limit ends the script.

**Fix:** When a slice is well overrun without yielding, end the run with a clear error, or run scripts off the interface thread.

### - [x] 1079. Switching Network Sync back on while playing can stop playback (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `net_new_session` starts every remembered count anew with the new connection (`net_run_events` too), wherever a session is started.
- **To verify:** `app::app_tests::a_new_network_session_starts_with_nothing_heard`

`src/app.rs:7701`: `net_frame` makes a new `NetSync`, whose `run_events` starts at 0 and `run` at false, but `net_run_events` keeps the count from the earlier connection. The difference is taken for a stop sent by another copy. Example: With Start/Stop Sync on, another copy starts or stops playback once, so `net_run_events` is 1. The person switches Network Sync off, plays, and switches it on again. In that same frame 0 differs from 1 and `run` (false) differs from playing (true), so AbleCraft calls `stop()` in the middle of the song, even with no other copy on the network.

**Fix:** Set `self.net_run_events = 0` where the new `NetSync` is started, beside `net_tempo_seen` and `net_playing_seen`.

### - [x] 1080. On Linux, the assistant setup copied from Settings > MCP stops working when AbleCraft runs from its AppImage (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. One shared helper, `desktop::program_file`, names the AppImage itself when AbleCraft runs from one; the assistant setup and the app-menu entry both use it.
- **To verify:** `desktop::program_file_tests::an_appimage_is_named_not_its_mount`

`src/mcp_live.rs:1885`: `mcp_client_config` names `current_exe()`, which inside an AppImage is a path in a temporary mount that goes away when AbleCraft closes. `src/desktop.rs` already uses the `APPIMAGE` variable for this reason, but this place doesn't. Example: A person runs the released `.AppImage`, copies the MCP setup into their assistant and later restarts AbleCraft. The command in the setup points into the old mount folder, which no longer exists, so the assistant can't start `--mcp-stdio` and never connects.

**Fix:** Use `APPIMAGE` when it is set, else `current_exe()`, through one shared helper.

### - [x] 1082. `wait_for_change` can miss the person pressing Play or Stop (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:30 UTC. `absorb_own` runs every frame, waits or not, and a play or stop target is dropped as soon as the engine no longer matches it.
- **To verify:** `mcp_live::wait_tests::the_persons_play_after_an_assistants_wakes_a_wait`

`src/mcp_live.rs:1191`: `absorb_own` runs only while an assistant is waiting, so a transport target that landed earlier stays in `own_target`. Unlike clip targets, a `Playing` target is dropped only after 60 s. The person's later press is then taken as the assistant's own. Example: An assistant sends `transport` play with no wait open. Ten seconds later the person stops playback, and the assistant then calls `wait_for_change`. The person presses Play: the old `Playing(true)` target matches, the snapshot is updated, and the wait ends with "Nothing changed while waiting."

**Fix:** Absorb landed targets every frame even with no waits, and drop a `Playing` target once the engine's state no longer matches it.

### - [x] 1083. `set_info` gives a wrong song length for a Set with tempo automation (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:08 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. `length_seconds` is measured through the Song Tempo lane (`secs_between`), as the export check already was (#650).
- **To verify:** `mcp::tests::set_infos_length_follows_the_tempo_lane`

`src/mcp.rs:316`: `length_seconds` is worked out from the Set's single tempo, while playback and export follow the Song Tempo lane. The export check was already corrected for this (#650), but this line wasn't. Example: A Set at 120 BPM has a tempo lane slowing it to 60 BPM. `set_info` and a script's `app.info()` report about half the real length, so an assistant asked for a 3-minute song builds one nearly 6 minutes long.

**Fix:** Use `crate::model::secs_between(s, 0.0, s.arrangement_end())`.

### - [x] 1167. The Allow window can show one script and run another (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:32 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 14:04 UTC. Each waiting question keeps the script text it shows (`McpPending::script`), and Allow runs the script only while it is that text; before, one slot was shared by all questions.
- **To verify:** `scriptview::tests::each_allow_runs_only_the_script_it_showed`

`src/scriptview.rs:519`: `script_asked` keeps the approved text in a single `script.asked` slot, and every new `script_run` request overwrites it while an earlier request is still at the front of the queue. Example: With "Ask me" on, an assistant sends `script_run` and the window shows harmless script A. It then sends `script_write` with script B (never asked) and a second `script_run`, which sets `asked` to B. The window still shows A because it draws `pending.front()`. The person clicks Allow, `asked == doc.text == B`, and B runs without having been shown.

**Fix:** Keep the shown text in each `McpPending` entry and compare the document with the text of the entry being allowed.
