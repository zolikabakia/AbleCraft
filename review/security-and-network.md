# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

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

- **Status:** Fixed in part
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 2, network, MCP, MIDI)
- **Fixed in part:** 2026-12-18 08:26 UTC, on top of commit `5d50bf8f`. `plugins::list` no longer scans in the frame: with no saved list it starts the first scan once on a thread of its own (`list_in`) and returns an empty list until it ends; the browser and Settings say "Looking for CLAP and VST3 plug-ins..." and repaint until then, and `missing::plugins_not_installed` reports nothing while it runs (rather than every hosted plug-in as missing). A plug-in that hangs while loading no longer freezes the window or a launch.
- **Still open:** that hanging plug-in still keeps the scan from ending, so no list is saved or shown, and the next start scans (and hangs, on its thread) again. Skipping a bundle that hung last time needs the scan done bundle by bundle with a marker saved before each load; the hosts' own `scan()` (vendored `soundcraft-vst3-host` / `soundcraft-clap-host`) loads every bundle in one call, and `plugin_info`/`instantiate` scan through it too.
- **To verify (the fixed part):** `plugins::tests::the_first_scan_never_holds_up_the_window`: with a scan that hangs until let go, five calls return an empty list at once, one scan runs, and its list is served once it ends. The builder saw it fail with the scan run in place (held up 4 s).

`src/plugins.rs:349`: `list()` falls back to `scan_hosted(false)`, against its own comment ("never loading a plug-in binary just to list them"), and runs from the browser, `missing.rs` and `model.rs` during a frame. The list is saved only after the whole scan, so a plug-in that hangs while loading means nothing is ever saved. Example: a fresh install (or plugin-list.json deleted) and one VST3 that hangs in its entry point: opening the browser calls `load_bundle`, which never returns; the window freezes, and every later start freezes the same way.

**Fix:** Run the first scan on a worker thread and return an empty list until it is done; save progress or skip a bundle that hung last time.

### - [x] 708. During the first plug-in scan the window still freezes when it needs a plug-in, as the scan holds the hosts' registry lock (#652's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:37 UTC, commit `156ab2cb` (medium review of part 2, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 12:18 UTC, on top of commit `9a96b53b`. While the first scan runs, `plugins::create` returns `WAITING_FOR_SCAN` and `plugins::info` nothing, without touching the hosts' registry (locked for the whole scan); the engine skips the device it couldn't make, and the window hands the Set over again when the scan ends (`App::plugin_scan_frame`), which makes it. `missing` already reports nothing during the scan (#652).
- **To verify:** `app::app_tests::plugins_wait_for_the_first_scan_without_waiting_on_it`: with the scan running, `create` says it is waiting for the scan and `info` gives nothing; the Set is handed over once when it ends. The builder saw it fail with the check taken out of `create`. Left: whether loading CLAP and VST3 entry points off the main thread suits every plug-in (the scan runs on a thread of its own since #652) needs a try-out with real plug-ins.

`src/plugins.rs:380`: #652 moved the first scan off the window thread, but the vendored hosts keep their registry mutex locked for the whole scan (`soundcraft_clap_host::scan()` takes `registry().lock()` and runs `ensure_scanned`, vendor/soundcraft-clap-host/src/registry.rs:83-85). Any window-thread call to `plugins::info`, `create` or `missing` waits on that lock: opening a Set with hosted plug-ins, the engine's sync, a device panel. The scan also loads plug-in binaries off the window thread, against this module's own rule (lines 6-7). Example: first start with no plugin-list.json, open a Set that uses a VST3: the sync calls `plugins::create` -> `instantiate_raw` -> `registry().lock()` and the window freezes until the scan ends, for good if a plug-in hangs while loading.

**Fix:** While `first_scan_running()`, have `info`, `create` and `missing` return early (the plug-in counts as pending), or make the scan let go of the registry lock between bundles; check that loading CLAP and VST3 entry points off the main thread is allowed.

### - [x] 709. An assistant can add clips and notes on a frozen track (#362's fix covers only devices) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:37 UTC, commit `156ab2cb` (medium review of part 2, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 12:28 UTC, on top of commit `e7a78bf0`. The assistant tools `add_clip` and `set_clip_notes` call `not_frozen` first, as the device tools do.
- **To verify:** `mcp::tests::a_frozen_track_takes_no_clips_or_notes`: on a frozen track both are refused as frozen and the track's clips stay as they were. The builder saw it fail with each check taken out.

`src/mcp.rs:376`: `add_device`, `set_device_control`, `reset_device` and `map_modulator` call `self.not_frozen(ti)`, but `add_clip` (line 376) and `set_clip_notes` (line 561) don't, while the Arrangement view blocks such edits (arrange.rs:736/755). Example: track 2 is frozen; an assistant calls add_clip {track:2, bar:0, notes:[...]} and is told 'Placed Clip ... on track 2'; the track still plays its frozen render, the notes aren't heard, and Unfreeze leaves the freeze out of date or loses them.

**Fix:** Call `self.not_frozen(ti)?` in `add_clip` and `set_clip_notes`, as the device tools do.

### - [x] 710. run_command file.save reports success to assistants and scripts when the save failed (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 10:37 UTC, commit `156ab2cb` (medium review of part 2, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 12:33 UTC, on top of commit `18554c61`. `file.save` run as a command is done when it saved, or when it asks for a name (a Set with no file yet); a save to the Set's file that failed returns not done, so `run_command` (assistants) and `app.command` (scripts) report it. Save As always asks for a name and is left as it was.
- **To verify:** `command_run::tests::a_failed_save_is_reported_as_not_done`: with the Set's folder being a file the save fails and the command reports not done; to a real folder it is done and the file is there. The builder saw it fail with the result ignored.

`src/command_run.rs:57`: `"file.save" => { self.save(false); }` throws away `save`'s result and leaves `did = true`, so `run_command` returns true: the MCP `run_command` tool answers 'Ran Save Set (file.save)' and the control channel's `app.command` answers ok after a failed write. MCP's own `save_project` does check the result. Example: the Set's file is read-only or the disk is full; an assistant runs run_command {id:"file.save"}, gets no error, and tells the person the project was saved.

**Fix:** `"file.save" => did = self.save(false),` (and the same for Save As where it applies).
