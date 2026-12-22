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

## #813 Session block move hands the play state to the wrong clip (came with #794)

- **Root cause:** `move_slot_block` reuses the single-clip `carry_play_state` inside its move loop.
  It finds the playing clip by slot number and reads the engine state as each move left it, so a
  clip carried onto a slot a later move reads from is carried again, and sideways moves overwrite
  one track's state with another's.
- **Change (app.rs):** one helper `carry_play_states(moves: &[(from_t, from_s, to_t, to_s)])` in
  three passes: (1) lock once, snapshot every source's play state (by the moved clip's id, or slot
  when the id is 0); (2) clear every source taken; (3) set each destination
  (`PlayState { slot: to_s, .. }`, `arr_off = true`). Read everything before any slot is written;
  `sync_engine_now()` first only if a destination is missing. Use it in `move_slot_block` and
  `move_session_clip`; delete `carry_play_state`.
- **Tests (`session::slot_block_tests`, through `move_slot_block`):** scenes 0-2 with scene 0
  playing, block dragged down one: the engine plays slot 1 with the old scene-0 clip's id; two
  playing tracks moved one track right: each state lands on its own clip.

## #814 An old Shift block of Session slots comes back (came with #795)

- **Root cause:** the block's anchor lives in `App.slot_range`, outside `Selection`; about 20
  places pick a clip with `sel.set_clip(..)` and leave the anchor, so `slot_block()` revives the
  block whenever the old focus slot is picked again.
- **Change (one rule):** move the anchor into `Selection` (selkeep.rs) as `slot_anchor`;
  `set_clip()` clears it; new `set_slot_block(anchor, focus)`; `keep()` drops it when the clip
  changes. Replace every `App.slot_range` use (`slot_block`, `slot_picked`, `extend_slot_block`,
  `slot_box_frame`, `move_slot_block`, the keyboard step, `pick_scene`, session.rs, `ActMark`).
- **Test (Harness mouse events):** Shift-click A1 to C3, click E5, click C3, Delete: only C3 empties.

## #815 + #838 Frozen tracks: block move/delete, Capture MIDI, Session Record and siblings

- **Root cause:** every frozen fix (#620, #669, #672, #780) added a check in the caller that was
  reported; the primitives that write `slots` or `arrangement` have none, so each new path slips
  through.
- **Change (app.rs, next to `no_clips_here`):** `clips_locked(ti) -> Option<String>` (frozen: no
  removing, moving away or editing its clips); `no_clips_here` = `clips_locked` or group (for
  adding); a `refuse(why)` helper that notifies. Put the check at the top of each primitive:
  `move_slot_block` (frozen source refuses the move, like `move_arr_range`), block delete and
  single-slot delete in `delete_selected`, the clip menu Delete, Cut in `copy(true)`,
  `crop_session_clip`, `move_session_clip` (its source), `capture_midi` (refuse on a frozen
  selected track; fallback skips frozen ones), `session_record` before arming, `record_into_slot`,
  `new_midi_clip`, `arr_new_midi_clip` (then `insert_empty_midi_clip`'s own #780 check is
  redundant), `place_slot_take` and `record_note`. Keep the existing checks in `duplicate_selected`,
  `add_item`, `paste`, `split_at_marker`, `capture_scene`, `convert_to_midi`, the MCP tool and
  Arrangement delete.
- **Test (one table test `app::app_tests::nothing_changes_a_frozen_tracks_clips`):** a frozen MIDI
  track with a slot clip and an arrangement clip; run each command through its App method; its
  `slots` and `arrangement` are unchanged and nothing is armed.

## #816 Arrangement Delete deletes a hidden Session block (came with #795)

- **Root cause:** `delete_selected`'s block branch and its single `ClipSel::Slot` branch have no
  view check, and the Session pick outlives a view switch (about six places switch views).
- **Change:** take those branches only when `self.view == View::Session`; in `copy(cut)` from the
  Arrangement, don't remove a slot clip.
- **Test (`app::app_tests`):** pick A1..B4 in Session, switch to Arrangement, `delete_selection()`:
  every slot clip stays.

## #817 Time selection over a folded group (came with #797/#798)

- **Root cause:** #797/#798 walk `visible_tracks()` filtered by `t0..=t1`; a folded group's members
  are hidden (and outside the range when `t1` is the group), and the group holds no clips.
- **Change (one helper in app.rs):** `arr_sel_tracks(t0, t1)`: the visible tracks in range plus
  every member (all depths) of each folded group among them. Use it in `delete_arr_range`,
  `move_arr_range` (a member keeps its track when `dt == 0`; with `dt != 0` and clips, refuse:
  "unfold <group> to move its tracks' clips to other tracks") and editops.rs `arr_target`.
  `delete_arr_range` returns true only when something was in range.
- **Test (`arrange::time_selection_tests`):** folded group G with two members holding clips over
  0..8, `arr_sel = (2, 6, G, G)`: Delete cuts 2..6 from both; a move by time moves the pieces;
  `dt = 1` is refused with the status.

## #807 Held Multi Sampler note jumps slices (#510 again)

- **Root cause:** a voice is bound to the zone's index plus its sample's address; slices share one
  sample, so after zones are removed or reordered `zones[v.zone]` passes the address check while
  being another slice.
- **Change (multisamp.rs):** keep the zone's part in `Voice` (`start`, `end`, `loop_start`,
  `looped`, `src`); `zone_clear` sets `rebind`; at the top of `process` (and in `zone_clear` if
  still pending) `rebind_voices()`: keep a voice whose zone still matches; else move it to the
  first zone that matches; else, with the zone count unchanged and the same sample, keep it (an edit
  of the held zone); else stop it. Remove the stop loop in `set_sample`. No allocation;
  O(voices × zones) once after a resend.
- **Tests:** three slices of one sample, hold slice 3, resend without slice 1: output equals an
  untouched reference and `v.zone` is 1; the same for a reorder; `a_replaced_sample_stops_its_notes`
  still passes.

## #832 Saturating Limiter hard-clips a second peak inside the lookahead (#128 again)

- **Root cause:** #128's single `hold` counter restarts only when `want <= env`, so a slightly
  smaller over-ceiling peak still in the line is forgotten and the release clamps it.
- **Change (fx4.rs):** drop `hold`; the target is the minimum `want` over the last `la + 1` samples
  (a monotonic min-deque in two fixed ring arrays sized in `prepare`, cleared in `reset`). Per
  sample: push, pop what left the window, `target = front`; `env = target` if lower, else release
  toward it. A lone peak gives exactly today's curve, so the sound changes only when a second peak
  sits in the lookahead; Lookahead off = a one-sample window, as today.
- **Test (`fx4::lookahead_tests`):** 48 kHz, Release 5 ms, Ceiling 0 dB: a 2.0 click, then 100
  samples later a 1 kHz burst at 1.98: max |y| ≤ 1 with no flat run;
  `a_peak_seen_ahead_is_held_down` passes unchanged; golden sounds unchanged.

## #834 + #835 Consolidate: empty clip; a part stops following track automation

- **Root cause:** #834: `midi_range_clip` hands over whole clips with their offset at the clip's
  start, so #750's 100,000-note cap counts from beat 0, and the envelope wrap walk starts at pass 0.
  #835: #613's "neutral" for a clip without the lane is the static `current_norm`, and a clip Pan or
  device envelope overrides the track lane in the engine, so the static value pins it.
- **Change (editops.rs, one helper and one rule):** `heard_part(c, at, end) -> ArrClip` trims a clip
  to the range (`start += d`, `offset += d`, `len` cut to `end`; `start - offset` unchanged, no new
  id); map `over` through it first so notes, grooves, envelopes and wrap walks see the trimmed clip;
  the wrap walk starts at the first heard pass. For #835 `neutral(t)` = the track lane's value at
  that beat (`auto_lane(target).map(|l| l.value_at(at + t))`), static value as fallback, Volume
  stays 1.0; over each clip without the lane and each gap, also put the track lane's points.
  Covers `consolidate_midi` and `consolidate_time_to_scene`.
- **Tests (`editops::tests`):** a 1-beat 64-note loop placed for 2,000 beats,
  `consolidate_midi(1990, 10)` gives 640 notes; clip A with a Pan envelope and B without under a
  track Pan sweep: the envelope over B equals the lane; the existing consolidate envelope tests
  still pass.
