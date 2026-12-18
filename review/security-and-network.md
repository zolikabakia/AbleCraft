# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(98).md`](../ISSUES(98).md).

### - [x] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code); the Network Sync id at `src/netsync.rs:247` is made the same way
- **Fixed:** 2026-12-05 22:43 UTC, on top of commit `20a6dd8`. `new_token` takes 32 bytes from the system's random source (`getrandom::fill`, already in the build through other crates; now a direct dependency) and keeps the hashed time only as a fallback.
- **Note:** 2026-12-09 18:03 UTC. No test can tell the fix apart: tokens from the old hasher were also 64 hex digits and different each time. Which source the bytes come from can only be read.

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [x] 648. Turning on Network Sync's Start/Stop Sync while the session plays leaves its transport state stale (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed:** 2026-12-18 09:17 UTC, on top of commit `7c4142d6`. `State::take` always keeps the session's transport in `run` (with its stamp); only counting a start or stop to act on (`run_events`) still needs Start/Stop Sync on. `net_frame` already sends a change only when the transport changes here, so switching the option on sends nothing by itself.
- **To verify:** `netsync::tests::start_stop_sync_switched_on_later_knows_the_session` (a copy without Start/Stop Sync knows the session started and doesn't act; switched on and stopped by hand, its stop stops the other copy), with `the_last_change_wins` now expecting the stop to be known but not acted on. The builder saw the new test fail with the old gate.

`src/netsync.rs:284`: `State::take` updates `self.run` only when `start_stop` is on (or while joining), so with it off `run` goes stale while `run_st` moves on. `net_frame` (app.rs:6974) calls `set_run` only when `st.run != rv.playing`, and `take` counts a run event only when `p.run != self.run`, both against the stale value. Example: copy C joins a stopped session with Start/Stop Sync off; copy A starts; C is started by hand and then turns Start/Stop Sync on. Stop on C sends nothing and A plays on; later A stops and C plays on.

**Fix:** Always keep `self.run = p.run` as the session's transport and gate only `run_events` and the app's reaction on `start_stop`, or resync `run` when Start/Stop Sync is switched on.

### - [x] 649. With Play & navigate permission an assistant can change saved settings through view.info and view.history_panel (#604 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed:** 2026-12-18 09:25 UTC, on top of commit `f635f9b0`. `command_level` refuses `view.info` and `view.history_panel`, next to `view.console`.
- **To verify:** `command_run::tests::assistant_commands_leave_the_saved_settings_alone` runs every command an assistant may run (all but File's) on a fresh window and checks the saved settings stay as they were, so any other such command is caught too; before the fix it named exactly `view.info` and `view.history_panel`. `mcp_live`'s `view_commands_that_edit_or_save_need_more` lists the two as well.

`src/mcp_live.rs:84`: `toggle_info_view` and `toggle_history_panel` write `prefs.show_info` and `prefs.show_history` and set `prefs_dirty`, the same kind of change #494 and #604 took away from assistants for zoom, Console, header side and Follow, but these two still fall under the `("view", _) => 1` arm of `command_level`. Example: an assistant calls run_command {"id":"view.info"}; the Info View switches off and the change is saved across restarts.

**Fix:** Add `view.info` and `view.history_panel` to the never-allowed list in `command_level`, next to `view.console`.

### - [x] 650. An assistant's export length check ignores tempo automation, so a render can take gigabytes of memory (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed:** 2026-12-18 09:31 UTC, on top of commit `93b366ad`. `export_job` measures the Arrangement with `model::secs_between` (through the Song Tempo lane, as the render plays it) instead of beats over the Set's tempo.
- **To verify:** `mcp::tests::an_export_is_measured_through_the_tempo_lane`: a Set at 999 BPM to beat 3,996 passes (4 minutes) and, with a Tempo lane down to 20 BPM, is refused as too long. The builder saw it fail without the fix.

`src/mcp.rs:121`: `export_job` works out minutes as `arrangement_end / song.tempo` from the base tempo only, while the render follows the Song Tempo automation lane, so the 20-minute memory bound can be passed many times over. Example: with Full permission an assistant builds a Set at 999 BPM with clips to beat 3,996 (about 4 minutes by the check) and Song Tempo automation down to 20 BPM; export_audio renders about 200 minutes, roughly 4.6 GB held in memory.

**Fix:** Measure the length through the tempo map (seconds integrated over the Tempo automation), or cap the render by its sample count.

### - [ ] 652. With no saved plug-in list, the first listing loads every plug-in binary on the interface thread, and a hanging plug-in hangs every launch (High)

- **Status:** Fixed in part
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed in part:** 2026-12-18 08:26 UTC, on top of commit `5d50bf8f`. `plugins::list` no longer scans in the frame: with no saved list it starts the first scan once on a thread of its own (`list_in`) and returns an empty list until it ends; the browser and Settings say "Looking for CLAP and VST3 plug-ins..." and repaint until then, and `missing::plugins_not_installed` reports nothing while it runs (rather than every hosted plug-in as missing). A plug-in that hangs while loading no longer freezes the window or a launch.
- **Still open:** that hanging plug-in still keeps the scan from ending, so no list is saved or shown, and the next start scans (and hangs, on its thread) again. Skipping a bundle that hung last time needs the scan done bundle by bundle with a marker saved before each load; the hosts' own `scan()` (vendored `soundcraft-vst3-host` / `soundcraft-clap-host`) loads every bundle in one call, and `plugin_info`/`instantiate` scan through it too.
- **To verify (the fixed part):** `plugins::tests::the_first_scan_never_holds_up_the_window`: with a scan that hangs until let go, five calls return an empty list at once, one scan runs, and its list is served once it ends. The builder saw it fail with the scan run in place (held up 4 s).

`src/plugins.rs:349`: `list()` falls back to `scan_hosted(false)`, against its own comment ("never loading a plug-in binary just to list them"), and runs from the browser, `missing.rs` and `model.rs` during a frame. The list is saved only after the whole scan, so a plug-in that hangs while loading means nothing is ever saved. Example: a fresh install (or plugin-list.json deleted) and one VST3 that hangs in its entry point: opening the browser calls `load_bundle`, which never returns; the window freezes, and every later start freezes the same way.

**Fix:** Run the first scan on a worker thread and return an empty list until it is done; save progress or skip a bundle that hung last time.
