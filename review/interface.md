# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(96).md`](../ISSUES(96).md).

### - [x] 67. A very long note or clip freezes the editors (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present; a fourth place: the note editor's beat lines (`src/detail.rs:1726`) draw every bar of a zoomed-out long clip (second pass of part 6a)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The envelope grid counts its lines (at most one per two pixels), loop seams start at the first visible pass (at most 512), E+click looks only near the click; lengths are limited as for #28.
- **Note:** 2026-12-07 00:59 UTC. The length limits are verified by `huge_lengths_are_held_in_reach` (fails without them); the three bounded loops (E+click, the envelope grid, the loop seams) were checked by reading only and are still to be tried.
- **Note:** 2026-12-11 14:49 UTC. Tests on 2026-12-11: `detail::huge_envelope_tests::a_huge_clip_draws_a_bounded_envelope_grid` and `arrange::loop_seam_tests::far_into_a_long_looped_clip_the_seams_are_bounded` each fail with their bound taken out (500,124 and 399,833 shapes). Still only read: E+click looking at the grid lines near the click.

The same kind of loop as #28, in three more places: E+click to split a note scans every grid step of
the note's length (`src/detail.rs:2172`); the clip envelope editor draws one grid line per beat over
the clip length (`:1119`, `while b <= len`); and arrangement loop seams draw one line per loop pass
(`src/arrange.rs:520`). A note of 1e9 beats (imported, or made by an assistant) hangs E+click; near
1e16 the envelope loop never ends, because `b += 1.0` stops changing `b`.

**Fix:** search for the split only near the click, draw only visible grid lines with a cap, and
start the seam loop at the first visible pass with a cap (as `draw_clip_body_at` does with 256).
With #28's limits on note and clip lengths, these become safe too.

### - [x] 76. Show Similar Files freezes the window while it analyses every sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Fixed:** 2026-12-05 21:59 UTC, on top of commit `20a6dd8`. Show Similar Files gathers and compares on a thread of its own (`browser_similar_job`), with a 'Looking for similar samples...' note, and compares at most 5,000 samples (`SIMILAR_MAX`).

`src/browser.rs:1705`: Show Similar Files scans every Places folder and opens and analyses every
candidate before it returns, on the interface thread and with no cap. With a library of thousands
of samples the window stops responding until it is done.

**Fix:** run it on a worker thread with a progress note, and cap the candidates (or reuse cached
features).

### - [x] 167. Settings > Audio lists the system's inputs every frame (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 16:11 UTC, on top of commit `4c07b09`. Settings > Audio lists the inputs once (`App::inputs`) and again with the rescan button, not every frame; see #290 for the engine locks.

`src/dialogs.rs:347` calls `list_inputs()`, which makes an audio host and lists every input device,
on each frame; the page also locks the engine twice a frame (`:361`, `:377`), and the MIDI page
calls `apply_clock_ports()` every frame (`:515`). The window stutters while the page is open.

**Fix:** list the inputs when the page opens (and on rescan), and read the sample rate and latency
from `self.rv`.

### - [x] 168. The browser does work that grows with the square of the list, every frame (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Note:** 2026-12-07 16:11 UTC. Fixed in part: `display_order` now finds each parent's children in one pass with its sort keys made once (tested in `a_long_list_is_ordered_quickly`, fails without it); the tag chips' `would_show` and `pass` still scan the list per chip.
- **Fixed:** 2026-12-08 13:49 UTC, on top of commit `394002a`. The rest of it: the filter chips' checks use the picks split by group once (`picked_by_group`, `row_passes`), and each group's live tags are worked out once a frame; a chip looks itself up instead of scanning every row and building strings.

`src/browser.rs:197` (`display_order`) scans every row for each top-level row, and with filters
shown `would_show` (`:1248`) and `pass` (`:1383`) scan every row per tag chip, building strings. A
folder of 20,000 WAVs is about 4e8 steps a frame: the window freezes.

**Fix:** group children by parent in one pass, and work out the tag sets once per list.

### - [x] 175. Cycle Blend's view caches analyses by memory address (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Note:** 2026-12-08 14:07 UTC. 2026-12-08: the view now shares the engine's analysis (`cycleblend::analysis_of`), kept with its sample by a `Weak` - freed with it, and never taken for a new sample at an old address. Still open: a new sample's analysis runs once on the interface thread.
- **Fixed:** 2026-12-08 17:22 UTC, on top of commit `d57bb02`. The rest of it: a new Cycle Blend sample is analysed on a thread of its own (`cycleblend::request_analysis`); the view shows 'Analysing the sample...' meanwhile instead of freezing, and a live Cycle Blend takes the analysis up in `process` when it is ready (`analysis_ready`, which never waits). Offline renders still analyse at once, so an export has it from its first sample.

`src/zoneview.rs:271` keys the analysis by the sample's pointer address: entries are never removed,
the analysis runs on the interface thread (a freeze per new sample), and a new sample at a freed
address shows the old sample's analysis.

**Fix:** keep the analysis with the audio data, drop it with the sample, and analyse off the
interface thread (with #49).

### - [x] 424. An effect added to an empty drum pad names its chain after the wrong note (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. An effect added to an empty drum pad names its chain after the pad's note (`KIT_BASE_NOTE + i`).
- **Note:** 2026-12-11 15:23 UTC. 2026-12-11: no test can tell the fix apart today: KIT_BASE_NOTE is 0, so the old name (note_name(i)) and the new one (note_name(KIT_BASE_NOTE + i)) are the same; a test adding an effect to an empty pad passed with the old line put back.

`src/kitview.rs:535`: the fallback name is `note_name(i as u8)` with i the pad index, not the pad's note `KIT_BASE_NOTE + i`, so '+ Add Pad Effect' on pad C1 titles the effect 'C-2 · Reverb'.

**Fix:** `note_name(crate::fx::KIT_BASE_NOTE + i as u8)`.

### - [x] 448. The MPE tab builds a curve for every note with expression each frame, visible or not (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-07 16:11 UTC, on top of commit `4c07b09`. The MPE tab draws a note's pitch curve only when the note is in view.

`src/mpe.rs:53`: a 17-point Vec and line shape per note per frame, including notes outside the view, so a clip with thousands of MPE-recorded notes slows the window.

**Fix:** skip notes outside `top`, and reuse one point buffer.

### - [x] 531. Velocity Ramp uses the old values on the frame they are dragged or reset (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)
- **Fixed:** 2026-12-09 16:40 UTC, on top of commit `289c039`. Velocity Ramp uses the values as set this frame (a reset or drag included).

`src/clippanel.rs:1305`: the ramp loop uses `ra`/`rbv`, read before the drag, instead of `na`/`nb`, so double-clicking the first value to reset it and clicking Ramp in the same frame gives the notes the old range.

**Fix:** Use `na` and `nb` in the ramp calculation.

### - [x] 536. Settings re-applies the performance settings every frame it is shown (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)
- **Fixed:** 2026-12-09 16:40 UTC, on top of commit `289c039`. The performance settings are applied only when one of them changed, not every frame Settings shows.

`src/dialogs.rs:417`: `self.prefs.apply_performance()` runs every frame the Settings page is open, not only when threads, effect resting or denormal flushing changed, so with the Audio page open the thread and denormal settings are applied 60 times a second.

**Fix:** Call it only when `pick`/`toggle` returned true for one of those settings.

### - [ ] 603. Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:06 UTC, commit `74057b7` (medium review of part 2)

`src/plugkeys.rs:22`: `own_other_window_in_front` returns true for any window of this process, so `plugin_keys_on` only sees that the main viewport isn't focused and reads the note keys from the system. Example: with a plug-in editor open, the person pops out the Console (View > Console > Pop Out) and types "saw" into its Find box; each letter is also read through `GetAsyncKeyState` and plays a note on the selected track.

**Fix:** check that the foreground window is one of the open plug-in editors (compare with the `plug_editors` handles), or exclude every egui viewport's window.

### - [ ] 617. Resizing the right half of a split Arrangement MIDI clip makes it partly or wholly silent (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/arrange.rs:981`: the `Drag::ArrResize` handler sets `ac.clip.length = nl` and ignores `ac.offset`, but `split` gives the right piece an offset into the full-length clip. Example: an 8-beat non-looping MIDI clip split at beat 4 gives a right piece with offset 4, len 4, length 8; dragging its right edge to 4.5 makes length 4.5, so `emit_notes` plays only 0.5 beat of the 4.5-beat piece, and shrinking it to 4 or less silences it.

**Fix:** set `ac.clip.length = ac.offset + nl`, and check the start and end markers the same way.

### - [ ] 618. A new empty MIDI clip in the Arrangement lands on top of the clips already there (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/arrange.rs:1779`: `arr_new_midi_clip` uses `arrangement.push`, while paste, duplicate, drag-landing and `clip_to_arrangement` use `replace_range` so that two clips never play over each other on one lane. Example: select a time range over an existing MIDI clip and choose Insert Empty MIDI Clip (lane menu, Ctrl+Shift+M or `actions.rs:176`), or double-click an empty lane less than a bar before the next clip; the clips overlap and both play.

**Fix:** insert with `t.replace_range(start, len, ArrClip::new(...))` and find the new clip's index by its id.

### - [ ] 620. A frozen track's clips can still be faded, deleted, split and duplicated (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/arrange.rs:771`: the fade handles start `Drag::Fade` without checking `frozen.is_none()`, unlike `ArrMove`/`ArrResize` just above, and `delete_selected` (`src/app.rs` about 2919-2935), `split_at_marker` (about `:4761`) and `duplicate_selected` don't check either. Example: freeze a track, then drag a fade handle on its render, or select it and press Del or split it; the render changes though frozen clips can't be edited, Unfreeze then silently drops the edit, and Flatten makes a deleted or split render permanent.

**Fix:** skip the fade handles and refuse delete, split and duplicate on frozen tracks, as `move_session_clip` and `drop_ok` do.

### - [ ] 622. Deleting several Ctrl+clicked Arrangement clips deletes only the focused one (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/app.rs:2927`: the `ClipSel::Arr` branch of `delete_selected` removes `arrangement[i]` and ignores `sel.multi()`, though moving a clip carries every picked clip. Example: Ctrl+click three clips on two tracks and press Del; one goes, two stay, and the multi-selection now points at shifted indices.

**Fix:** delete every `(track, idx)` in `sel.multi()` plus the focused clip, highest index first per track, in one Undo step, then clear `multi`.

### - [ ] 619. Create Follow Action Chain loops back to the track's first clip, not the clip the chain started from (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/session.rs:1296`: the chain's last clip gets `FollowAction::First`, which the engine's `follow_slot` takes as the first filled slot of the whole track. Example: clips in slots 0, 2, 3 and 4 (slot 1 empty); running the command on slot 2 gives slots 2 and 3 Next and slot 4 First, so after slot 4 the engine jumps to slot 0, outside the chain.

**Fix:** when a clip sits above the chain's start, give the last clip a target that returns to it (a jump within the chain), or say in the docs that the chain must start at the track's first clip.

### - [ ] 621. A fade or resize drag can jump to another clip partway through (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/arrange.rs:976`: `Drag::ArrResize { track, idx }` and `Drag::Fade { track, idx, .. }` find their clip by list index only, while `ArrMove` follows its clip by id. Example: hold a clip's right edge and press Del while still dragging; `delete_selected` removes `arrangement[idx]`, the next clip slides into `idx`, and the rest of the drag resizes (or fades) that clip.

**Fix:** store the clip id in `ArrResize`/`Fade`, find the clip by id each frame, and end the drag if it is gone, as `ArrMove` does.

### - [ ] 623. Dragging a Session track's name sideways can drop it in the wrong place when columns differ in width (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:30 UTC, commit `3cb785a` (medium review of part 6a)

`src/session.rs:919`: the number of columns moved is the pointer distance divided by the dragged column's own width (`r.width()`), but columns have their own widths (`col_w_of`) and an open Chain Mixer adds chain columns. Example: a narrow track at `MIN_COL_W` next to tracks widened to 400 px, dragged onto the middle of the second wide column to its right, jumps several tracks past where it was let go.

**Fix:** find the column under the pointer with `col_at(&widths, ...)` over the shown columns, as the drop code at `:459` does, and map it back to its track.

### - [ ] 624. Drum pad and rack chain pan readouts show values 50 times too large (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:35 UTC, commit `035bfb4` (medium review of part 6b)

`src/kitview.rs:324`: `fmt_pan` takes -1..1 and multiplies by 50 itself (its test: `fmt_pan(-0.5) == "25L"`), but this caller passes `pan * 50.0`; the same at `src/kitview.rs:636` (pad panel knob) and `src/rackview.rs:170` (rack chain pan field). Example: a pad's Pan dragged full right (1.0) shows "2500R", and 0.02 shows "50R".

**Fix:** pass `mix.pan` / `ch.pan` without the `* 50.0`.

### - [ ] 625. With file extensions hidden, tags added to a sample never show (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:35 UTC, commit `035bfb4` (medium review of part 6b)

`src/browser.rs:979`: the My Tags lookup uses `r.name` before the extension is stripped (`:985`), but Add... stores the tag under `browser_sel`, the stripped name. Example: untick Show File Extensions, select kick.wav (shown as "kick"), Add... "punchy"; the tag goes to `prefs.user_tags["kick"]` but `rows_for` looks up `user_tags["kick.wav"]`, so it's neither in the Tags row nor in the My Tags filter.

**Fix:** key tags (and favourites) on the file path or the full name everywhere, or strip before the lookup.

### - [ ] 626. A drum kit's return-chain effects are toggled and removed by positions found in the old copy, which can crash (#530 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-12 13:35 UTC, commit `035bfb4` (medium review of part 6b)

`src/kitview.rs:398`: the on-dot does `nd.kit_returns[k].devices[j].on = !dv.on` and Remove does `nd.kit_returns[k].devices.remove(j)` (`:438`), with `j` counted over the snapshot `d`, the problem #530 fixed for pad effects by looking them up by uid. Example: when `nd.kit_returns[k]` has fewer devices than `d.kit_returns[k]` this pass (an earlier edit this frame, as in the #530 test), removing the last chip panics out of bounds; if the order differs, another effect is toggled or removed.

**Fix:** find the device in `nd.kit_returns[k]` by `dv.uid` for both the toggle and the removal; extend the #530 test to the return chains.

### - [ ] 627. Arrow keys in the User Library get stuck on empty-folder placeholder rows (Low)

- **Status:** Open
- **Found:** 2026-12-12 13:35 UTC, commit `035bfb4` (medium review of part 6b)

`src/browser.rs:2008`: `browser_keys` puts rows with `item: None` and an empty name into `visible`, so Up/Down can select "", and the next press finds the current row by name, always the first "" row. Example: Places > User Library with several empty folders open; pressing Down lands on the first placeholder (nothing highlighted) and you can never move past the placeholders.

**Fix:** skip rows with `r.item.is_none()` when building `visible`, as the drawing does.
