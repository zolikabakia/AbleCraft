# Code review findings: Song model and editing

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(50).md`](../ISSUES(50).md).

The undo history is capped (`prefs.undo_limit`, 10–2000), so it cannot grow without limit.

No finding in this category is open or waiting to be verified (every one is in `FIXED.md`).

### - [x] 1002. Adding a scene at the end while any track is frozen shows a false '<track> is frozen: unfreeze it first to change its clips' notice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:35 UTC. Song::fix (fix_set_wide) pads a frozen track's kept original slots up to the scene count with the track's own (grow only, never cut), as insert_scene and duplicate_selected already did; Add Scene at the end, Capture Scene and Consolidate Time to New Scene no longer make keep_frozen_clips put a frozen track back with a false notice
- **To verify:** app::app_tests::a_scene_added_at_the_end_leaves_a_frozen_track_alone (a frozen track, a scene appended, finish_edit: no frozen notice, the original's slots match the scenes; on the old code it fails with '5 MIDI is frozen: unfreeze it first...'); full suite 1129

`src/app.rs:1762`: `append_scene` (app.rs:3192), Capture Scene (app.rs:2585) and Consolidate Time to New Scene (editops.rs:547) push a scene and call `Song::fix` (model.rs:3372), which pads each track's `t.slots` with a None but never a frozen track's kept original `fz.slots`. `keep_frozen_clips` then sees the frozen track's slots change while the original's stayed the same, puts the old slots back and notifies `clips_locked`. Example: freeze track 1, Capture MIDI on track 2 with every slot full: the status says '1 Audio is frozen...' though nothing touched track 1, replacing the capture's own message.

**Fix:** In `Song::fix`, also pad `fz.slots` for a frozen track (as `insert_scene` and `duplicate_selected` already do), or compare slots without trailing Nones. Test: freeze a track, `capture_midi`/`append_scene` on another, `finish_edit`: no notice names the frozen track (fails today).

### - [x] 1003. Insert, Delete or Paste Time inside a frozen track's render tail is undone on that track with a 'frozen' notice (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:39 UTC. A one-settle flag, App::time_edit_settle, set by Insert Silence and Cut / Duplicate / Delete / Paste Time; keep_frozen_clips takes it first (so it never lingers) and lets that settle through: a whole-Set time edit may move a frozen track's render, its tail included, as it moves every other track
- **To verify:** app::app_tests::a_time_edit_in_a_frozen_tracks_render_tail_goes_through (original 0..4, render 0..8, Insert Silence 6..10: no frozen notice, the render's tail starts at 10; with the flag ignored it fails, '1 MIDI is frozen...'); full suite 1130

`src/app.rs:1772`: Freeze renders the arrangement as one clip from beat 0 to `beats` (app.rs:5393), past the original's last clip by the effects' tail. A time edit in that tail splits and shifts the frozen clip but changes nothing in the kept original, so `keep_frozen_clips` puts the frozen clip back and notifies '<track> is frozen', though the person made a whole-Set time edit. Example: original 0..4, reverb tail rendered to 0..8, Insert Time at beat 6: every other track moves, the frozen one doesn't.

**Fix:** Let the time-edit commands through (a flag `keep_frozen_clips` honours for that settle, or accept a change that matches the same time edit applied to the committed state). Test: frozen track, original ends at 4, render 8 beats; `insert_time(6.0, 4.0)` + `finish_edit`: no frozen notice (fails today).
