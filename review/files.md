# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(106).md`](../ISSUES(106).md).

### - [x] 506. A launch whose hand-over write fails takes the single-instance socket from the copy still running (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)
- **Fixed:** 2026-12-09 14:20 UTC, on top of commit `289c039`. A launch that reached the running AbleCraft but couldn't finish the hand-over runs beside it and opens its Sets itself; it never takes over the running copy's socket.
- **Note:** 2026-12-09 18:15 UTC. Needs a try-out on Linux or macOS (where the socket file could be taken over), with a running copy that breaks off a hand-over: on Windows there is no file to take, and whether the write fails is a matter of timing.

`src/single.rs:155`: in `claim_at`, when `Stream::connect` succeeds but `write_all`/`flush` fails, the code falls through to `ListenerOptions::try_overwrite(true)`, which on Linux and macOS unlinks the running copy's socket and binds a new one. If the running copy closes early (busy, or at its reader limit), the second launch gets EPIPE, replaces `ablecraft.sock` and runs as 'First': two windows, later Sets go to the newer one, and the first copy, which may hold unsaved work, can no longer be handed anything.

**Fix:** Take over only when the connect itself failed; when the write fails, retry once or return `Start::Beside` / `First(None)` without overwriting.


### - [x] 609. The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.

`src/desktop.rs:87`: the user's `mimeinfo.cache` (which holds every application's file associations, not only AbleCraft's) and the other registration files are written with a plain `std::fs::write`, against the project rule that saved files go through `write_atomic`. Example: AbleCraft is killed, or the disk fills, while it rewrites `~/.local/share/applications/mimeinfo.cache` at startup; the file is left truncated and the desktop loses its default apps for other file types.

**Fix:** write these files with `crate::files::write_atomic`.

### - [x] 713. Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them (Medium)

- **Status:** Fixed in part (plug-ins named, not rendered)
- **Found:** 2026-12-20 10:42 UTC, commit `156ab2cb` (medium review of part 3, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 16:03 UTC, on top of commit `c086031f`. Returns, Main and group tracks play what reaches them and have nothing of their own to render, so the export can't freeze them; a new `missing::chains_not_portable` finds the ones whose chains use plug-ins, and Export Portable Set names them in its closing message (their plug-in effects are missing on a computer without them) instead of calling the Set portable without a word. (Rendering them to audio is not done.)
- **To verify:** `missing::portable_tests::a_portable_export_names_the_plug_ins_it_cant_freeze`: a plug-in on Return A and on Main: the export's message names both. The builder saw it fail without the message.

`src/missing.rs:308`: `tracks_to_freeze` walks only `song.tracks` and drops `is_group`, and `freeze_track` takes only a track index. Example: a reverb plug-in on Return A and a limiter plug-in on Main: the export says it's done, but on another computer both are missing-plug-in placeholders and the reverb and limiting are silently gone.

**Fix:** Also render or flag returns, Main and groups whose chains use plug-ins, and name in the closing notice what couldn't be made portable.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the naming half is proven (the test fails with the message left out), but the plug-ins on returns, Main and groups are still not rendered, as the Fixed line says, so an exported Set still isn't portable. Status: fixed in part.
- **Why the rest isn't done (builder, 2026-12-20 21:10 UTC, on top of commit `61699b1c`):** it can't be done safely without a decision from the person, because rendering these chains changes what the Set is. Freezing works per track: `engine::render_track` renders a track's *own* clips through its chain, and the frozen track plays that audio in its place. A return, a group or Main has no clips of its own: its sound is the mix of every track sending or routed into it, so "rendering" it means printing that whole incoming mix through its plug-ins. That print would then have to play from a new audio track, with the return's or group's plug-ins switched off and the bus muted. From then on (1) changing a send level, a member track's clips, its volume or its automation no longer changes the printed reverb or bus sound, so the exported Set behaves unlike the original and in ways no message can show; (2) a group's print doubles with its members unless the members are muted too, which takes their sound out of every other route (their sends to returns); (3) printing Main bakes the whole song into one file, and the Set is then a bounce, not a Set; (4) the engine has no render pass for a bus's output on its own (render_track mutes every other track, so a return renders silent), so a new pass is needed, with Delay Compensation and tails matching the live mix to sound the same. None of this is a bug fix; it is a choice of what "portable" should mean. Options for the person: (a) keep it as it is now: the plug-ins are named at the end of the export (done, proven); (b) print returns and groups to new audio tracks as described, muting the buses and accepting (1) and (2); (c) refuse Export Portable Set while a return, a group or Main uses a plug-in, saying which. Until one is chosen the status stays Fixed in part.

### - [x] 772. On Windows another account can still take over the hand-over pipe after AbleCraft exits: the pipe's secret name can be listed and never changes (#126 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:05 UTC, commit `1e79adff` (Cycle 3 medium review, part 3)
- **Fixed:** 2026-12-21 22:20 UTC. On top of commit 0c39e763. The cause: #126's fix guarded the hand-over pipe with a secret part in its name, but on Windows any account can list the pipes and see the name, and the secret never changes - a name can't say who is listening. Now a launch checks, before sending anything, that the process serving the pipe runs as the same Windows user (GetNamedPipeServerProcessId, then that process's token user SID against this one's with EqualSid; a process it can't look into counts as another's). A pipe served by another account gets nothing - not even a probe - and the launch opens its Sets itself, beside it. (Elsewhere the socket is a file in the user's own folder.)
- **To verify:** single::tests::a_pipe_of_another_user_gets_nothing (Windows: claim_at with the pipe's server taken to be the System process, another account's: fails without the fix, the Set is handed over; with this user's own AbleCraft it still is) and single::tests::a_second_launch_hands_its_sets_over (the real check, through the real pipe)

`src/single.rs:106`: Any user can list `\\.\pipe\` while AbleCraft runs and see `ablecraft-A-<secret>`; `instance.key` never changes. With A's AbleCraft closed, user B creates that pipe and answers `--ok`: A's next double-click on a Set connects to it, returns Start::Handed and exits, so AbleCraft never opens and B learns the Set path.
- **Held back:** 2026-12-21 UTC. It came back after a fix (#126 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Give the pipe a security descriptor that allows only the current user's SID, and have the client check the server's owner (`GetNamedPipeServerProcessId` plus a token or SID check); or rotate the secret on every start.
- **Checked 2026-12-22 00:20 UTC (fix run 4 validation, `499a0998`): not proven, held back.** The test's "another user" case (the System process) is turned away because OpenProcess/OpenProcessToken fail in an ordinary run, before any SIDs are compared: with the EqualSid comparison replaced by `true` the test still passes. Taking out the `server_is_ours` call is caught, and the same-user case goes through the real pipe lookup. Still needed: a test where the SID comparison decides (a process of another user that can be opened, or a stand-in SID that differs).

### - [x] 932. Converting a looping Session clip to MIDI loops a different stretch than the audio (#829 again: its fix covers the arrangement clip) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 13:19 UTC. As the researched solution: `model::played_region(clip, placed)` and `PlayedRegion::shape(midi)` hold the one rule for which part of a clip plays and how a derived clip loops (a looping Session clip counts as looped; an Arrangement clip by how long it is placed); Convert to MIDI (both arms) and Slice to New MIDI Track use it, with no copy left (src/model.rs, src/convert.rs, src/editops.rs).
- **To verify:** `app::app_tests::converting_a_looping_session_clip_keeps_its_loop` (an 8-beat looping slot clip, (start, loop start) (0, 4) and (6, 4), through Convert to MIDI and Slice: (8, 4, 0) and (4, 0, 2); checked to fail, loop start 0, on the old code).

`src/convert.rs:263`: The Slot branch analyses start_marker..clip_end and leaves loop_start at 0, ignoring the audio's loop_start: an 8-beat clip looping 4..8 becomes MIDI looping 0..8.

**Fix:** As the arrangement branch: convert from min(start_marker, loop_start), set midi.loop_start and start_marker relative to it. One shared helper for both branches.

### - [x] 964. A launch that opens its own Sets beside the running copy still brings that copy's window to the front (came in with #913's fix) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 08:50 UTC, commit `d7a83a3e` (Builder's note during the CraftLibs job (#913))
- **Fixed:** 2026-12-23 13:14 UTC. As the researched solution: `read_handover` also says whether the END line came, and the listener brings the window forward only for a real empty-launch hand-over (END, or an older AbleCraft's line), not for a connection closed with nothing said; `claim_at` checks the paths before connecting, and a launch with a path that can't be handed over only asks (PROBE) and opens beside (src/single.rs). #913's test no longer waits for the flag.
- **To verify:** `single::tests::a_launch_that_opens_its_sets_beside_leaves_the_window_alone` (a launch with a two-line path and a bare connect-and-close: no window-forward; an empty launch still brings it forward; checked to fail without the listener change).

`src/single.rs:321 (claim_at), the FRONT flag`: Since #913 a launch whose paths can't go as one line of text runs beside the running copy and opens its Sets itself. On the way it connects to the running copy and closes the connection with nothing said, and the running copy treats any closed connection as a plain second launch: it sets the process-wide `FRONT` flag and brings its window forward, over the new copy that is opening the Sets. Found by the builder while fixing the CI clash of #913's test (note in #913's section, 2026-12-23 07:40 UTC).

**Fix:** Decide Beside before connecting (check the paths first, then claim), or have the launch say `BESIDE` before closing so the running copy leaves its window alone; only a launch that hands over (or has no Sets) brings it forward. Test: a launch with a line-break path leaves `FRONT` unset; a plain second launch still sets it.

### - [x] 973. Loading a kit or rack, or opening a Live Set, reloads all settings from disk and re-applies them to the engine (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-23 14:53 UTC. A side-effect-free `prefs::saved_places()` reads the Places folders (no folders set, nothing handed to the engine); `load_als`, `load_preset_device`, opening a Set's audio and `load_rack_preset` use it, and `rack_pads` takes the places from its caller (the .als reader passes its own) (src/prefs.rs, src/als.rs, src/library.rs, src/app.rs).
- **To verify:** `library::places_tests::loading_a_rack_preset_leaves_the_settings_alone` (a drum rack preset loaded as a kit and as a preset device: the Performance settings aren't applied again; checked to fail when the places are read through `Prefs::load`).

`src/library.rs:368`: `rack_pads`, `load_als` and `load_preset_device` call `Prefs::load()` only to read `places`; it also runs `set_locations` and `apply_performance`, overwriting the library/autosave folders and THREADS/REST/FLUSH_DENORMALS with stored values. `rack_pads` ignores the `places` its caller has (als.rs:899).

**Fix:** Pass `places` into `rack_pads`; read places with a side-effect-free getter (`with_store(|s| s.get().places.clone())`). Test: loading an .adg leaves a changed thread setting alone.

### - [x] 974. On Windows a launch can take a busy pipe for 'nothing running' and start a second full copy (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-23 15:56 UTC. `claim_at` connects through `connect_patiently`: a connect that fails because the pipe is busy (ERROR_PIPE_BUSY on Windows, would-block elsewhere: `pipe_busy`) is tried again every 40 ms for up to 2 s instead of being taken for "nothing running"; any other failure (no such pipe) is taken at once, as before (src/single.rs).
- **To verify:** `single::tests::a_launch_waits_out_a_busy_pipe_and_hands_over` (a running listener, the first three connects failing as a busy pipe does: the launch hands its Set over; checked to fail, the launch taking over instead, without the retry); a try-out on Windows double-clicking two Sets quickly.

`src/single.rs:312`: `Stream::connect` fails with ERROR_PIPE_BUSY while the running copy has no free instance waiting (between accepts, or in its 20x10 ms wait for stalled readers); any connect error is taken as nobody answered. Two Sets double-clicked quickly can open a second window.

**Fix:** On a busy/temporary connect error wait and retry briefly (WaitNamedPipe semantics); take over only when the pipe doesn't exist. Test: a listener busy with one client; a second launch retries and hands over.

### - [x] 975. An SFZ instrument that keeps its regions in `#include`d files loads as 'no samples in it' (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 13:20 UTC, commit `0b39e885` (Cycle 8 medium review, parts 1-8)
- **Fixed:** 2026-12-23 16:01 UTC. Before parsing, `sfz::load` puts each `#include "file"` line's file in its place (`with_includes`): named relative to the instrument's folder, a plain relative path inside it (no `..`, drive or link out: `files::inside_without_links`), at most 8 deep, all of it within the main file's size limit; an include that can't be used is left out and said with the missing samples (src/sfz.rs).
- **To verify:** `sfz::tests::an_instrument_with_its_regions_in_an_include_loads_them` (a main file holding only #include lines: the included region loads, the include out of the folder is said; checked to fail, "no samples in it", without the expansion).

`src/sfz.rs:166`: `parse` drops every `#` line other than `#define`, so `#include "mapping.sfz"` is lost; many free SFZ instruments (the SFZ Instruments library in FREE_LIBRARIES) split their regions this way.

**Fix:** Resolve `#include` relative to the .sfz's folder with a depth limit and the same size limit as the main file (and no escaping the instrument folder); at least report skipped includes. Test: a main file with only `#include` loads its regions.
