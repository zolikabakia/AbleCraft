# Code review findings: Security and network

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(82).md`](../ISSUES(82).md).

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

### - [x] 195. In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 12:33 UTC, still present (targeted review of the outside-input code)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. In live mode `save_set` first takes each hosted plug-in's state from its running instance (`App::take_hosted_states`, shared with File > Save).

`src/mcp.rs:450` writes `serde_json::to_string(&self.song)`, skipping `App::set_json_of`, which asks the engine for each CLAP/VST3 plug-in's state first. The person tweaks a VST3 synth without saving, an assistant calls `save_set {file:'mix'}`, and MCP/mix.ablecraft reopens with the old patch (or the defaults if the Set was never saved). The same gap as #148.

**Fix:** in live mode, save through `set_json_of`, for example by handling `save_set` in `mcp_live.rs` the way `export_audio` is handled.

### - [x] 364. `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. `map_modulator` refuses a control past the 256th; the Device View's modulator and lane menus list the first 256.
- **Note:** 2026-12-09 18:03 UTC. Needs a hosted plug-in with more than 256 controls: built-in devices have fewer, and a hosted plug-in's list comes only from loading it.
- **Note:** 2026-12-12 UTC. The MCP half is verified: test `mcp::tests::a_modulator_maps_only_the_first_256_controls` (a stand-in hosted plug-in with 300 controls, through the test-only `plugins::STAND_IN`) is refused at control 300 and maps control 256 as 255; it fails with the `k > u8::MAX` check taken out. Still only read: the Device View's modulator and lane menus listing the first 256.

`src/mcp.rs:504`: the control's index `k` is stored with `k as u8`, which wraps (also line 501, and `src/detail.rs:631`). On a VST3 synth with 600 parameters, mapping an LFO to parameter 300 stores 44, so the LFO moves parameter 44 (say the master volume) while the answer says 300.

**Fix:** refuse `k > u8::MAX` with an error, or widen the model's target index.

### - [x] 368. Network Sync shows as on with no error when its thread cannot start (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 16:46 UTC, on top of commit `07a31e6`. A failed thread start is reported in `state.error`.

`src/netsync.rs:259`: `NetSync::start` turns a spawn failure into `thread: None` with `.ok()`, leaving `state.error` empty and `port` at 0, so Settings shows it on and the person sees no reason the other copies never sync.

**Fix:** on `Err`, set `state.error` to the spawn error so the setting reports it.

### - [ ] 601. A copy that joins a session whose tempo never changed can still switch it to its own tempo (#480 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:06 UTC, commit `74057b7` (medium review of part 2)

`src/netsync.rs:237`: the join guard keeps a joining copy's tempo stamp at counter 0, but a session copy that never changed its tempo (or set it during its own join window) also has counter 0, so `take` breaks the tie on `Stamp(0, id)` by comparing random ids and the newcomer wins half the time. Example: copy A starts at 128 BPM and plays alone past `JOIN_WINDOW` with stamp (0, idA); copy B starts at 100 BPM and its first packet carries (0, idB); with idB > idA, A switches the running session to 100 BPM, which #480 was meant to prevent.

**Fix:** give a joining copy a stamp that loses every tie (for example `Stamp(0, 0)` while `fresh`), or raise a copy's counter to at least 1 when `fresh` turns false; extend `a_joining_copy_cant_switch...` to a session copy whose stamp is still at 0.

### - [ ] 602. Rescanning plug-ins loads every VST3 in the standard folders, even when they are turned off or replaced (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:06 UTC, commit `74057b7` (medium review of part 2)

`src/plugins.rs:237`: the timing and logging loop in `scan_hosted` calls `find_bundles(&default_search_paths())` and `load_bundle` on each bundle, ignoring the folders set by `set_folders`/`configure` (and skipping the person's extra folders). Example: someone sets `ABLECRAFT_PLUGIN_PATH`, or unticks the standard folders in Settings, to keep out a VST3 that hangs or crashes on load; Rescan Plug-Ins still loads it from `C:/Program Files/Common Files/VST3` into the process, and AbleCraft hangs or crashes anyway.

**Fix:** loop over the folders the host was configured with (keep that list and use it here), or drop the pre-load and rely on `soundcraft_vst3_host::scan()`.

### - [ ] 604. At the 'Play & navigate' level an assistant can still change saved settings through View > Console, header side and Follow (#494 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:06 UTC, commit `74057b7` (medium review of part 2)

`src/mcp_live.rs:81`: `command_level` gives level 1 to every `view.*` command not held back by name, which includes `view.console` and `view.headers_left` (they flip `prefs.show_console` / `prefs.arr_headers_left` and set `prefs_dirty`), and `options.follow` changes `prefs.follow`. Example: with permission at Play & navigate, an assistant calls `run_command {id: "view.headers_left"}`; it runs without asking and the person's saved layout changes and is written to their preferences.

**Fix:** hold back `view.console`, `view.headers_left` and `options.follow` by name like the zoom commands (or give them a level that allows changing settings), and add them to `view_commands_that_edit_or_save...`; better, derive the level from whether a command sets `prefs_dirty`.
