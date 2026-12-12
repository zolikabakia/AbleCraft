# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(55).md`](../ISSUES(55).md).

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
- **Fixed:** 2026-12-12 15:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 15:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 15:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 17:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 18:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 19:40 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 21:00 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 22:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-12 23:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-13 00:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The Linux registration files (the MIME package, the menu entry, the icon and the shared mimeinfo.cache) are written with write_atomic.

`src/desktop.rs:87`: the user's `mimeinfo.cache` (which holds every application's file associations, not only AbleCraft's) and the other registration files are written with a plain `std::fs::write`, against the project rule that saved files go through `write_atomic`. Example: AbleCraft is killed, or the disk fills, while it rewrites `~/.local/share/applications/mimeinfo.cache` at startup; the file is left truncated and the desktop loses its default apps for other file types.

**Fix:** write these files with `crate::files::write_atomic`.
