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

