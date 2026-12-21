# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(90).md`](../ISSUES(90).md).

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

### - [x] 770. An SFZ file with a huge offset, end or loop_end overflows: a panic in debug builds, the wrong part of the sample in release, on the audio thread (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:05 UTC, commit `1e79adff` (Cycle 3 medium review, part 3)
- **Fixed:** 2026-12-21 05:01 UTC, SFZ offset, end and loop points are read as at most 2^40 frames (MAX_ZONE_FRAME) and their +1 saturates; the Multi Sampler's z_start_k, z_end_k and z_ls_k bound their count of 4096 frames the same way, and Song::sanitize bounds a zone's start, end and loop start from a Set file
- **To verify:** sfz::tests::a_region_with_a_huge_offset_and_loop_end_plays_without_overflow (loads an SFZ with offset, end and loop_end of 1e30 through sfz::load and plays it in the engine: fails without the fix, the start usize::MAX) and multisamp::tests::a_huge_zone_place_is_bounded (fails without the fix, the frame count wraps)

`src/sfz.rs:362`: Lines 239-242 turn these values into `usize` with a saturating `as`, so `loop_end=1e30` becomes `usize::MAX` and line 362's `le + 1` / `e + 1` overflows. The zone's `start` is never bounded either (`Song::sanitize` clamps only gain, tune and pan): with `offset=1e30` the engine sends the start as `(start/4096) as f32` = 2^52, and `multisamp.rs:238` (`(v as usize) * 4096`) overflows on the audio thread (wrapping to 0 in release, so the wrong part plays).

**Fix:** In `parse`, clamp offset, end and loop points to a sane frame count (the sample's length, or 2^40); use `saturating_add` at sfz.rs:362-363 and `saturating_mul` in the `z_*_k` handlers. Test: an SFZ region with offset and loop_end of 1e30 loads and plays without overflow.

### - [ ] 772. On Windows another account can still take over the hand-over pipe after AbleCraft exits: the pipe's secret name can be listed and never changes (#126 again) (Low)

- **Status:** Open
- **Found:** 2026-12-21 04:05 UTC, commit `1e79adff` (Cycle 3 medium review, part 3)

`src/single.rs:106`: Any user can list `\\.\pipe\` while AbleCraft runs and see `ablecraft-A-<secret>`; `instance.key` never changes. With A's AbleCraft closed, user B creates that pipe and answers `--ok`: A's next double-click on a Set connects to it, returns Start::Handed and exits, so AbleCraft never opens and B learns the Set path.
- **Held back:** 2026-12-21 UTC. It came back after a fix (#126 again), so, as the person asked, it is left out of the next fix run; the person decides when it goes back to the builder.

**Fix:** Give the pipe a security descriptor that allows only the current user's SID, and have the client check the server's owner (`GetNamedPipeServerProcessId` plus a token or SID check); or rotate the secret on every start.

### - [x] 773. On Windows, 64 connections to the hand-over pipe that send nothing stop every later hand-over for good (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 04:05 UTC, commit `1e79adff` (Cycle 3 medium review, part 3)
- **Fixed:** 2026-12-21 07:11 UTC, The hand-over listener keeps a second handle to each reader's connection (TryClone) and, when a new connection arrives, ends the read of every reader stalled past HANDOVER_WAIT with CancelIoEx on Windows (interprocess reads pipes overlapped, so the read returns), so silent connections no longer pile up readers until every later hand-over is dropped; elsewhere the reads' own time limit already did this
- **To verify:** single::tests::many_silent_connections_dont_stop_the_hand_overs_for_good (keeps 72 silent connections open over nine waits, then hands a Set over through claim_at: fails on Windows without the fix, the Set never arrives)

`src/single.rs:264`: `set_recv_timeout` has no effect on Windows pipes (as the comment on `HANDOVER_WAIT` says), so a stalled `read_until` never returns. Each stalled reader keeps `live` raised; after 64 the listener drops every new connection, so every later launch opens beside instead of handing over.

**Fix:** Close stalled connections from the listener (keep a handle and disconnect after `HANDOVER_WAIT`), or use overlapped reads with a timeout. Test: a connection that sends nothing is dropped after the wait and `live` goes back down.

### - [x] 799. Opening a Set freezes the window while it loads: the file and every sample in it are read and decoded on the window's thread (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-21 14:05 UTC, commit `a80d4c01` (the person's report): "opening up 1.ablecraft freezes the app while it tries to load, for a short time"
- **Fixed:** 2026-12-21 15:00 UTC, on top of commit f177d431. File > Open, the recent files and Sets handed over by a double-click or another launch now read the Set and decode its samples on a worker (App::open_path, load_opened): the window goes on drawing with the Set before in place and an "Opening <name>... (Esc stops it)" note, and the Set is put in place when it arrives (App::poll_opening, each frame), with the same notices as before (samples on another computer, what this computer hasn't got; for a Live Set what AbleCraft has no version of). Esc stops it; another Set put in place, or a change made to the Set on screen, while it loads wins (the load is dropped and the note says so). Live Sets (.als) the same. Only ABLECRAFT_OPEN (pictures at start) still opens at once (open_path_now). Not tried on the person's own Sets (left alone, as asked); timed only on test Sets
- **To verify:** app::open_in_background_tests (an_ablecraft_set_opens_while_the_window_draws, a_live_set_opens_while_the_window_draws, a_change_made_meanwhile_wins: an open held back by a test gate through the whole app; fail without the fix, the Set is replaced at once on the window's thread)

`src/app.rs:4242` (`open_path`) calls `load_set` (`src/app.rs:7596`), which reads the JSON and then decodes every sample the Set names (`Song::reload_audio`, `:7620`), all on the window's thread; `replace_song` follows there too. The window draws nothing and takes no input until all of it is done, so a Set with many or long samples (the person's `1.ablecraft`, 470-670 KB of JSON plus its samples) freezes it for a while. An `.als` opened through `als::load_als` does the same.

**Fix:** Read and decode on a worker; keep the window drawing with an "Opening <name>…" note (and a way to cancel), then put the Set in place when it arrives; a Set opened or a change made meanwhile wins as in the other background loads. Same for `.als`. **Test:** an open whose loading is held back (a test hook) leaves frames drawing and the old Set in place; once released, the new Set is in place, and its notices (refused samples, missing items) still come.
