# Researched solutions for findings that came back

Findings that came back after a fix (or came in with one) sit out one fix run, then go to the
builder with a solution worked out here: the root cause (why the earlier fix missed the case),
the change, the sibling paths it must also cover so the bug can't come back a third time, and the
test that must fail without the fix. Written by a separate reviewer (read-only research, 2026-12-22);
the builder may choose a better way if it finds one, and says why in the finding's Fixed line.
A section is deleted when its finding moves to `FIXED.md`.

## #822 Long recording grows the take's chunk list on the audio thread (#18 again)

- **Root cause:** #18's fix (`keep_take_room`) makes only the chunks ahead of time. The list
  holding them (`Take.chunks`, `Vec::with_capacity(256)`) and the `takes` map entry are still
  made and grown in `render`. `playing_asks_for_no_memory` hides it: the take starts during the
  warm-up blocks and only about 6 chunks are counted.
- **Change (engine.rs):** (a) `Rt.spare_lists: Vec<Vec<Vec<f32>>>`; the `or_insert_with` closure
  becomes `Take { chunks: self.spare_lists.pop().unwrap_or_default() }`. (b) `keep_take_room(armed)`
  keeps `armed + 1` spare lists of capacity 512 and calls `rt.takes.reserve(armed)`. (c) For each
  live take with little room left, make a list twice the size outside the lock; under the lock move
  the chunk headers over (`extend(drain(..))`) and swap; drop the old list after unlocking.
  (d) app.rs's `std::mem::take(&mut rt.takes)` leaves a map with no room: drain it instead
  (filtered by `slot_rec`), which keeps the capacity.
- **Also cover:** slot takes (same line, keyed by `slot_rec`).
- **Test (`take_chunk_tests`):** one armed track recording, `keep_take_room(1)` between blocks as
  the screen does, `render(512)` for more than 300 chunks; count allocations in `render` from the
  very first recording block: (0, 0). Fails today at the first block and at chunk 257.

## #803 Network Sync packet from any internet address changes tempo and transport (#26/#766)

- **Root cause:** #766 put the "local sender" check inside `learn()`, not where packets come in, so
  `run`'s `bye` branch and `lock().take(&p)` still act on any sender.
- **Change (netsync.rs):** move the per-packet body of `run` into
  `fn handle(state, known, peers, readout, p, from, now)`; at its top return unless `from` is a
  local address (`local_ip`). `learn()`'s own check becomes redundant (remove it). Harden `bye`:
  drop a peer only when `peers.get(&p.id)` has the same `addr` as `from`. Fix `local_ip`'s doc
  (it mentions "the sender's own /24", which the code doesn't do).
- **Tests (through `handle`, `from` = 203.0.113.5):** a packet with tempo 33, a higher stamp and
  run off leaves tempo, run and stamps unchanged; a forged `bye` with a known peer's id keeps the
  peer; the same packet from 192.168.1.2 is taken.

## #825 A second copy marks the plug-in another copy is scanning as hung (came with #652)

- **Root cause:** #652's marker `plugin-scan-{host}.loading` is one shared file with no owner, so
  `take_hung` can't tell a live copy's scan from a crashed one, and a second copy's `note(None)` or
  `quitting()` deletes the first copy's marker.
- **Change (plugins.rs `scan_guard`):** per-process markers `plugin-scan-{host}-{pid}.loading`.
  Each process opens `plugin-scan-{pid}.lock`, takes `File::try_lock()` (std; the OS frees it on
  a crash) and keeps the File in a `static OnceLock<File>`. `take_hung` lists the markers and tries
  each owner's lock: would block = owner alive, leave it; taken or missing = owner gone, skip the
  bundle and delete marker and lock file. `note`/`quitting` touch only their own marker. Read the
  old unsuffixed marker once as "owner gone". Re-read `plugin-skip.json` right before writing it.
- **Tests:** a marker whose lock is held (a second handle in the test) is left alone; the same with
  no lock held is taken; `quitting` leaves another pid's marker alone.

## #826 wait_for_change wakes on the assistant's own launches, transport and selection (#497 again)

- **Root cause:** #497 subtracts only the assistants' edit steps (`own_edits`); `playing`, `clips`
  and `sel` are compared with the snapshot from the wait's start, with no record of what the
  assistant caused (a quantized launch lands after the wait began).
- **Change (mcp_live.rs):** around each assistant call: if the selection changed, copy it into
  every waiting snapshot; record the transport and clip states the call asked for
  (`McpState.own_target`). In the wait loop, before `differences`, `absorb_own`: a field that
  reached the assistant's target is copied into the snapshot and the target cleared; a clip target
  is also cleared once that launch is neither queued nor playing (so the person's own later launch
  still wakes the wait). Any new `LiveSnap` field must go through `absorb_own`.
- **Tests (`wait_tests`):** launch scene 2 quantized, then wait, run the engine past the bar: no
  wake; `select` then wait: no wake; the person's launch during the wait: wakes.

## #839 Windows CLI modes return at once and lose the exit code (came with #800)

- **Root cause:** cmd and PowerShell decide from the exe's subsystem, before it runs, whether to
  wait. A window program (#800) is not waited for; `AttachConsole` brings output back but can't make
  the shell wait or collect the exit code.
- **Change:** keep `ablecraft.exe` a window program (#800). Add a small console program
  `ablecraft-cli` (`[[bin]]`, no GUI dependencies): it runs `ablecraft.exe` beside it with the same
  arguments, relays stdout/stderr, inherits stdin and exits with its exit code. Ship it in
  tools/package-windows.sh and the installer script; say in USAGE and README to use `ablecraft-cli`
  on Windows for command-line modes.
- **Test:** extend tools/check-windows-exe.py (Windows CI): the cli exe is subsystem 3;
  `powershell -NoProfile -Command "& '<cli>' --stress '<unwritable>\r.md'; exit $LASTEXITCODE"`
  returns non-zero; `--version` prints. Keep the check that ablecraft.exe is subsystem 2. Don't
  test with `cmd /c` (it waits even for window programs, hiding the bug).
