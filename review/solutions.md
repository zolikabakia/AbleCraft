# Researched solutions for findings that came back

Findings that came back after a fix (or came in with one) sit out one fix run, then go to the
builder with a solution worked out here: the root cause (why the earlier fix missed the case),
the change, the sibling paths it must also cover so the bug can't come back a third time, and the
test that must fail without the fix. Written by a separate reviewer (read-only research, 2026-12-22);
the builder may choose a better way if it finds one, and says why in the finding's Fixed line.
A section is deleted when its finding moves to `FIXED.md`.

## #850 + #920 Paste/Duplicate Time change automation outside the pasted range
- **Why the earlier fix missed it:** #811 (`d98b28f4`) added the "hold the old value on both sides of the piece" points only behind `if new_lane`, assuming an existing lane was already framed by `insert_time_in`'s held gap. That is wrong twice: (a) with no point at or after `at`, `insert_time_in` adds nothing (`if after`) - #850; (b) with points after `at`, the held point it puts at `at` falls inside the range `paste_piece` then deletes - #920.
- **Root cause:** `src/model.rs:3878-3896` (`insert_time_in`) adds the held points `(at,v)`/`(at+len,v)` only when `after`; `src/model.rs:3924` (`paste_piece`) `retain(!(at <= beat < end))` removes `(at,v)` too; `src/model.rs:3929-3936` frames only a new lane.
- **The change:** one framing rule in `paste_piece`, the same for every lane (drop the `new_lane` branch):
  1. After `ensure_auto` and before the `retain`, read both edge values from the lane as `insert_time` left it: `v_in = l.value_at(at)`, `v_out = l.value_after(end)`; on an empty lane use `held` for both (a lane `ensure_auto` just made gives `held`, so #811's behaviour stays).
  2. `retain` as now, then extend with the piece's points.
  3. If `at > 1e-6` and no point lies in `(at-2e-6, at)`, push `(at-1e-6, v_in, curve 0)`.
  4. If no point is within 1e-9 of `end`, push `(end, v_out, curve 0)`.
  5. Sort (stable). Put it in a helper `frame_piece(l, at, end, v_in, v_out)` with a doc naming #811, #850, #920. Leave `insert_time_in`'s `after` guard alone (plain Insert Time is right).
- **Siblings to cover:** `paste_time` calls `paste_piece` for live tracks (`model.rs:4067`) and frozen originals (`model.rs:4073`); `duplicate_time` (`model.rs:4086`) goes through `paste_time`; callers `app.rs:5029`, `app.rs:5114`; Main's tempo lane is in `all_tracks_mut`. `delete_time_in` (`model.rs:3798-3820`) is already right (inserts `(a,va)`, `(a,vb)` after its retain): the model for this rule.
- **Test:** `model::time_tests::a_pasted_piece_leaves_an_existing_lane_alone_outside_it` through `Song::paste_time`/`duplicate_time`: (1) #850: Volume `(0,0.5)`,`(8,0.5)`, paste at 16 a chunk ending at 0.9: `value_at` 12, 16-1e-3, end+0.5, end+50 all 0.5; (2) #920: `(0,0)`->`(32,1)`, copy [24,28), paste at 16: `value_at(8)==0.25`, `value_at(16-1e-3)`~0.5, `value_at(20)==0.5`; (3) Duplicate Time of [8,12) on `(0,0)`,`(4,1)`: 1 after the copy; (4) #811's test still passes. Old code: a ramp at 12 and 0.9 after the piece; 0.375 at beat 8. (#920 is held back this run; the shared rule fixes it with #850 - say so in its row.)

