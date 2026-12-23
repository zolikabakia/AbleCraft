# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(108).md`](../ISSUES(108).md).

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

### - [x] 912. While a background Rescan runs, every loaded plug-in reads as missing and its controls stop working (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 04:38 UTC. `plugins::info` answers from the tables already read (`INFO_SEEN`, filled the first time each plug-in's table comes from its host - a plug-in in use has been asked) before it looks at the scan; only a table never read waits for the scan, so a Rescan no longer makes loaded plug-ins read as missing, and `Device::set/get` and MCP controls keep working. `create` still waits for any scan, as the host's registry is held then (src/plugins.rs). `list()` already answered from its kept list during a rescan.
- **To verify:** `plugins::tests::a_read_plug_in_answers_during_a_scan` (a plug-in table read before answers with a scan running and its control turns; one never read waits; with the scan checked first, as before, it answered None).

`src/plugins.rs:635`: `rescan_in` sets the same `scanning` flag as the first scan, so `first_scan_running()` is true: `info()` returns None for every hosted id and `list()` is empty. The rack shows a loaded synth as 'not installed', `Device::set/get` do nothing and MCP set_device_control fails.

**Fix:** Keep a separate first-scan flag for `info()`/`listed()`, or answer from the loaded registry and last list during a rescan; block only `create()` of unloaded ids. Test: during a rescan a loaded plug-in's info and controls answer.

### - [x] 913. A Set path that isn't valid UTF-8, or holds a newline, is acknowledged by the running copy but never opens (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)
- **Fixed:** 2026-12-23 04:44 UTC. As the Fix line's second way: a launch hands its Sets over only when every path goes as one line of text (valid text, no line break); otherwise it runs beside the running copy and opens its Sets itself (`claim_at`, src/single.rs).
- **To verify:** `single::tests::a_path_that_cant_go_as_one_line_isnt_handed_over` (a path holding a line break: the launch runs beside the running copy and nothing reaches the running copy's intake; the old code handed it over).
- **Note:** 2026-12-23 07:40 UTC (CraftLibs job). The fix's test broke `single::tests::a_second_launch_hands_its_sets_over` on Linux and both Macs in CI run of `9ca83d80`: the launch that runs beside closes its connection with nothing said, which brings the running copy's window forward (the process-wide `FRONT` flag), and the test didn't take `FRONT_TURN`. The test now takes it and waits for its own closed connection to set the flag before handing the turn on; the four other tests whose connections can set it (`two_launches_at_once_make_one_first`, `a_hand_over_cut_off_partway_opens_nothing`, `a_hand_over_of_too_many_sets_is_not_taken`, `ack_tests::a_hand_over_not_taken_stays_with_the_launch`) take it too (test-only changes; the single-instance tests passed 8 runs in a row on Windows after it, one in three or six failed before). For the next fix run: the launch that runs beside could send `PROBE` before closing, so the running copy's window doesn't jump forward.

`src/single.rs:327`: The launch writes `abs.to_string_lossy()` one per line: invalid bytes become U+FFFD and a newline splits a path in two. The running copy still sends ACK, so the second launch exits as Handed and the Set never opens.

**Fix:** Send the path as raw OS bytes with a length prefix (or escaped), or refuse to hand over (`Beside`) when `to_str()` fails or the path holds '\n'. Test: a path with a newline is not handed over (or arrives whole).

### - [ ] 932. Converting a looping Session clip to MIDI loops a different stretch than the audio (#829 again: its fix covers the arrangement clip) (Medium)

- **Status:** Open
- **Found:** 2026-12-23 02:10 UTC, commit `7bd598e7` (Cycle 7 medium review, parts 1-8)

`src/convert.rs:263`: The Slot branch analyses start_marker..clip_end and leaves loop_start at 0, ignoring the audio's loop_start: an 8-beat clip looping 4..8 becomes MIDI looping 0..8.

**Fix:** As the arrangement branch: convert from min(start_marker, loop_start), set midi.loop_start and start_marker relative to it. One shared helper for both branches.
