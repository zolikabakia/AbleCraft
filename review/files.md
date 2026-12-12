# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(96).md`](../ISSUES(96).md).

### - [x] 506. A launch whose hand-over write fails takes the single-instance socket from the copy still running (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)
- **Fixed:** 2026-12-09 14:20 UTC, on top of commit `289c039`. A launch that reached the running AbleCraft but couldn't finish the hand-over runs beside it and opens its Sets itself; it never takes over the running copy's socket.
- **Note:** 2026-12-09 18:15 UTC. Needs a try-out on Linux or macOS (where the socket file could be taken over), with a running copy that breaks off a hand-over: on Windows there is no file to take, and whether the write fails is a matter of timing.

`src/single.rs:155`: in `claim_at`, when `Stream::connect` succeeds but `write_all`/`flush` fails, the code falls through to `ListenerOptions::try_overwrite(true)`, which on Linux and macOS unlinks the running copy's socket and binds a new one. If the running copy closes early (busy, or at its reader limit), the second launch gets EPIPE, replaces `ablecraft.sock` and runs as 'First': two windows, later Sets go to the newer one, and the first copy, which may hold unsaved work, can no longer be handed anything.

**Fix:** Take over only when the connect itself failed; when the write fails, retry once or return `Start::Beside` / `First(None)` without overwriting.


### - [ ] 605. An SFZ region meant only for a controller (key -1 or an on_locc trigger) sounds on every key (#503's fix doesn't cover it) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)

`src/sfz.rs:212`: `note_value("-1")` returns None, so `lokey=-1 hikey=-1` (the SFZ way to mark a region as controller-only, such as pedal or noise samples with `on_locc64`) falls back to 0-127, and regions with `on_locc*`/`on_hicc*` triggers aren't skipped the way release, round-robin and random-layer regions are (#503). Example: a piano SFZ has `<region> sample=pedal_down.wav lokey=-1 hikey=-1 on_locc64=64`; loaded as a Multi Sampler, the pedal noise covers keys 0-127 and plays with the piano on every note.

**Fix:** treat a key of -1, or any `on_locc`/`on_hicc` opcode, as not played by notes: skip the region and count it in `skipped`.

### - [ ] 608. A warped clip that starts before its audio's first beat plays out of time up to its first kept warp marker (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)

`src/als.rs:1208`: warp markers before the clip start are dropped, then the start pin is drawn from the first marker in the file at the clip's average tempo instead of being interpolated between the markers on either side of beat 0. Example: markers (s=-2, b=-4), (s=-1.5, b=-2), (s=0, b=0), (s=3, b=4) and the clip shifted 3 beats: the pin comes from (-2, -4) at the average tempo instead of from the markers around beat -3, so the audio before the first kept pin plays in the wrong place.

**Fix:** when markers were dropped, place the pin at 0 by interpolating between the last dropped marker and the first kept one; add a Live Set import test.

### - [ ] 606. On a file system without hard links, double-clicking a Set starts a second AbleCraft instead of handing it over (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)

`src/single.rs:119`: when `hard_link` fails because the file system can't make links (FAT/exFAT, many profiles redirected to a network share), the key file is never written, and `read(&path).unwrap_or(k)` returns a new random key on every launch, so each launch has a different pipe name. Example: APPDATA is redirected to a share that refuses hard links; opening a Set while AbleCraft runs starts a second copy.

**Fix:** when `hard_link` fails and `path` still doesn't exist, fall back to `write_atomic(&path, k)` (or a `create_new` open) before reading it back.

### - [ ] 607. The Linux desktop entry breaks when AbleCraft's path holds %, $, a quote, a backtick or a backslash (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)

`src/desktop.rs:47`: the `Exec=` line is written without the escaping the Desktop Entry spec requires (inside the quotes `"`, `` ` ``, `$` and `\` need a backslash and `%` must be doubled), and `entry_program` reads it back without unescaping. Example: the AppImage is at `/home/u/Apps/AbleCraft 100%.AppImage` or `/home/u/$apps/AbleCraft.AppImage`; the desktop sees an invalid field code or expands the variable, so opening a .ablecraft file doesn't start AbleCraft.

**Fix:** escape the path as the spec says (`%` to `%%`) and unescape in `entry_program`; add a round-trip test.

### - [ ] 609. The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:10 UTC, commit `a57370d` (medium review of part 3)

`src/desktop.rs:87`: the user's `mimeinfo.cache` (which holds every application's file associations, not only AbleCraft's) and the other registration files are written with a plain `std::fs::write`, against the project rule that saved files go through `write_atomic`. Example: AbleCraft is killed, or the disk fills, while it rewrites `~/.local/share/applications/mimeinfo.cache` at startup; the file is left truncated and the desktop loses its default apps for other file types.

**Fix:** write these files with `crate::files::write_atomic`.
