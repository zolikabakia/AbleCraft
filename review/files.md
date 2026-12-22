# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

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

### - [x] 846. Two AbleCraft launches at the same moment both open a window, and on Linux/macOS the first loses its hand-over socket (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 21:10 UTC. `claim_lock`: a per-user lock file (one per socket name, in AbleCraft's folder) that each launch holds from its connect to its listener made or its Sets handed over (`File::try_lock`, waiting up to 8 s, then going on as before). So the second of two launches at once finds the first and hands over instead of opening a window and, on Linux and macOS, replacing the first one's socket (src/single.rs). The tests that close a connection without a word (which asks for the window) or read that process-wide flag now take turns and let it land before giving up their turn (`FRONT_TURN`, `settle_front`): `a_second_launch_hands_its_sets_over` failed when the Single-instance tests ran on their own.
- **To verify:** `single::tests::two_launches_at_once_make_one_first` (six rounds of two launches started together: one first, listening; the other hands its Set over; fails every time with the lock off).

`src/single.rs:325`: Both launches fail `Stream::connect` and reach `ListenerOptions::new().name(name).try_overwrite(true).create_sync()`. On Unix the second unlinks the first one's socket, so the first window never gets a hand-over again; on Windows the launch that can't create the pipe goes on as `Start::First(None)`. Selecting two Sets in Explorer/Finder with AbleCraft closed starts two processes together.

**Fix:** Take a per-user lock file around connect-or-create; when creating fails or the lock is held, wait briefly and retry `connect` instead of overwriting. Test: two threads claiming at once: one becomes first, the other hands over.

### - [x] 853. Slicing, Separate Stems or Consolidate after an Undo can overwrite sample files a saved Set still uses (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 21:51 UTC. One rule, `App::file_stamp(dir)`: the number in new slice, stem and consolidated-audio file names is the Set's next number that no file in that folder has as a word of its name (Undo winds the Set's counter back, so it alone came round again). Used by `slice_to_new_midi_track`, `separate_stems` and `render_audio_range` (src/editops.rs). Two stem tests made a stem fail by putting a folder where its file would go, which new files now step round; they use a test-only hook in `write_render` instead (`FAIL_RENDER_WRITE`, src/engine.rs).
- **To verify:** `app::app_tests::slicing_after_an_undo_leaves_the_first_slices_alone` (slice, Undo, slice another clip of the same name: the first slices' files are unchanged and the second are files of their own; on the old code 'Loop 12 01.wav' was overwritten).

`src/editops.rs:574`: Output names are stamped with `self.song.uid()`; `next_uid` is part of `Song`, so Undo winds it back and the same stamp is handed out again, and `write_render` overwrites the file. Also at line 684 (`separate_stems`) and 836 (`render_audio_range`). Slice 'Loop', save, Undo, slice another 'Loop': the saved Set's slices are overwritten.

**Fix:** Make names unique on disk: skip an existing path (add a counter), or stamp with something Undo doesn't rewind (`new_clip_id()`). Test: slice, Undo, slice again: the first files are unchanged.

### - [x] 865. Export Portable Set says no track uses a plug-in when the plug-in tracks failed to freeze (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:26 UTC. `export_portable_to` keeps the tracks whose freeze failed; with none frozen it says 'froze no track' (not 'no track uses a plug-in'), and it names them: 'Couldn't be frozen, so they still need their plug-ins: ...' (src/missing.rs).
- **To verify:** `missing::portable_tests::a_portable_export_names_a_track_that_failed_to_freeze` (a plug-in track whose render can't be written, by the test hook `FAIL_RENDER_WRITE`: the export names it as still needing its plug-ins; the old code said 'no track uses a plug-in').

`src/missing.rs:385`: When `todo` was not empty but every `freeze_track` failed (`frozen` empty) and `absent` is empty, the export reports 'no track uses a plug-in' and calls the Set portable; on another computer that track is silent.

**Fix:** When `frozen` is shorter than `todo`, name the tracks whose freeze failed and say they still need their plug-ins. Test: a forced freeze failure is reported by track name.
