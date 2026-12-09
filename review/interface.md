# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 66. The note editor copies the whole Set every frame when folded to the scale (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. The note editor's scale fold reads the key and scale only (`Song::key_scale`, `KeyScale::has`, tested in `key_scale_answers_as_the_set`), not a copy of the whole Set each frame.

`src/detail.rs:1475`: with Fold set to the scale, the note editor calls `self.song.clone()` every
frame to ask `in_scale`, which needs only the key and scale. On a big Set that copies everything 60
times a second: stutter, CPU and memory taken from the audio. The same clone is at `:899` and in
`snap_notes_to_scale` (`src/app.rs:2205`).

**Fix:** borrow `self.song`, or copy just the key and scale.

### - [x] 67. A very long note or clip freezes the editors (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present; a fourth place: the note editor's beat lines (`src/detail.rs:1726`) draw every bar of a zoomed-out long clip (second pass of part 6a)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The envelope grid counts its lines (at most one per two pixels), loop seams start at the first visible pass (at most 512), E+click looks only near the click; lengths are limited as for #28.
- **Note:** 2026-12-07 00:59 UTC. The length limits are verified by `huge_lengths_are_held_in_reach` (fails without them); the three bounded loops (E+click, the envelope grid, the loop seams) were checked by reading only and are still to be tried.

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

### - [x] 77. The Groove chooser reads every groove file every frame while open (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. The Groove chooser's library grooves are read once (`library::user_grooves`) and read again when a browser section is opened or a groove saved.

`src/clippanel.rs:520`: the menu calls `scan_dir` and `load_groove` on every file in
`User Library/Grooves` on each frame it is open, so with many grooves the menu lags.

**Fix:** build the list once when the menu opens, or cache it and refresh in `refresh_folders`.

### - [x] 80. A very short fader jumps to +6 dB when pressed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. A fader squeezed to no travel ignores the press, and a value that isn't a number is never taken.

`src/widgets.rs:453`: when the fader is 8 points tall or less, its track height is 0 or negative;
with no pointer movement `0/0` is NaN, `clamp` keeps it, and `meter_db(NaN)` falls through to 6.0.
Squeeze the mixer and press a fader without moving: +6 dB.

**Fix:** skip the drag maths unless the height is above 1, and keep the old value when the result
is not finite.

### - [x] 82. The interface takes the engine lock every frame to read the sample rate (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present, and in more places: every device display reads `engine.lock().sr` (`src/detail.rs:578`), Session View locks once per visible empty slot of armed audio tracks (`src/session.rs:318`), and `audio_input_tick`, `grid_feedback` and the repaint check lock every frame (`src/app.rs:5559`, `:5590`, `:5342`, `:6994`) (second pass of part 6a)
- **Fixed:** 2026-12-07 16:11 UTC, on top of commit `4c07b09`. The control bar reads the sample rate, and the browser the preview's position, from the frame's read-only view (`rv.sr`, `rv.preview`, published by the engine with its other readouts): no engine lock every frame.

`src/controlbar.rs:899` reads `self.engine.lock().sr` on every frame, and `src/browser.rs:1779`
locks the engine every frame while a preview waveform shows. The interface then waits on audio
blocks, and the audio thread can wait on the interface.

**Fix:** read `self.rv.sr`, as `:866` already does, and report the preview position through `rv`.

The browser has no rename, delete or move actions on files (it only adds and removes Places
folders), so it cannot lose files.

### - [x] 156. Dragging the loop brace's start handle can crash AbleCraft (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 6a)
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. `min`/`max` instead of `clamp`, which cannot panic.

`src/arrange.rs:837`: `snap(beat).clamp(0.0, end - grid)` panics when the loop is shorter than one
grid step (a 1-bar loop with a 2-bar fixed grid, or zoomed far out), and unsaved work is lost.

**Fix:** `.max(0.0).min((end - grid.min(end)).max(0.0))`, or limit the step to the loop's length.

### - [x] 161. Moving an arrangement clip sweeps up automation it passes over (Medium)

- **Status:** Fixed in part, see #540
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:19 UTC, still present (targeted review of the main interface views)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. A clip drag notes the automation points under the clip when it begins (`record_clip_automation`) and moves only those (`move_clip_automation`, tested in `a_dragged_clip_carries_only_its_own_automation`), not points it passes over.
- **Note:** 2026-12-09 07:46 UTC. A clip dragged onto another track and then sideways applies the source track's automation records to the destination: see #540.

`src/arrange.rs:753`: with Lock Envelopes off, each drag frame moves the points under the clip's
current position, so points the clip slides over are carried along: a volume dip at beats 8–9 ends
up at 20–21 after dragging a clip from 0 to 16.

**Fix:** record which points were under the clip when the drag starts, and move only those.

### - [x] 162. A clip dropped or pasted onto a group or frozen track disappears (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:19 UTC, still present (targeted review of the main interface views)
- **Fixed:** 2026-12-05 17:28 UTC, on top of commit `07a31e6`. Clips can't be moved, dropped or pasted onto a group or frozen track (Session moves, Arrangement lane moves, Paste); a note says why.
- **Note:** 2026-12-06 16:50 UTC. Paste onto a frozen track verified by the test App (`scene_mappings_follow_and_clips_stay_off_groups`, fails without the fix); the drop path is still to be tried.
- **Note:** 2026-12-07 00:59 UTC. The Arrangement lane drop and the Session move now check for group and frozen tracks in the code (read, not yet tried).

`src/arrange.rs:729`: moving a clip between lanes only compares the track kind, and group tracks
are Audio; `move_session_clip` (`src/app.rs:2516`) and Paste (`:4188`, `:4197`) don't check groups
or frozen tracks either. A group lane draws only its members' clips, so the clip can't be seen; a
clip on a frozen track is dropped by Unfreeze.

**Fix:** skip group and frozen tracks as drop or paste destinations in all three places.

### - [x] 165. Automation points snap to the grid with Snap off (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. Automation points drawn with Snap to Grid off land where they are put.

`src/arrange.rs:1808`: `auto_lane_ui` has its own snap that ignores Snap to Grid, so new points land
on grid lines (while dragging them is free).

**Fix:** pass the view's snap setting into `auto_lane_ui`.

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

### - [x] 174. The Drum Synth's pads can leave a note held (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. The pressed pad is remembered (egui memory) and its note-off sent on any release.

`src/devview.rs:746`: a pad sends its note-off only when released over the same pad; press, drag
off and release, and the note stays held.

**Fix:** remember the pressed pad and send its note-off on any release.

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

### - [x] 176. Loading Cycle Blend's source B also fills an empty A (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 16:33 UTC, on top of commit `4c07b09`. Loading Cycle Blend's source B before A leaves A empty (a zone with no sample), not filled with B's sample.

`src/zoneview.rs:321`: Load... on B with no A also puts the sample in A, though the comment says A
stays as it is, so blending is a no-op until A is replaced.

**Fix:** leave A empty, or say so in the comment and the hint.

### - [x] 177. A theme test races the other theme tests (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 23:05 UTC, on top of commit `394002a`. `every_theme_makes_a_craft_theme` takes `theme::tests::turn()` (now `pub(crate)`).

`src/craftui.rs:153` (`every_theme_makes_a_craft_theme`) changes the global theme and Look trims
without taking `theme::tests::turn()`, which the other theme tests take, so they fail at random.

**Fix:** take `crate::theme::tests::turn()` (made `pub(crate)`) at the start of the test.

### - [x] 178. The status bar's clip overview copies the whole clip every frame (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. The status bar's clip overview draws the selected clip in place, no copy, and only a few notes a pixel.

`src/controlbar.rs:1055` clones the selected clip with all its notes each frame and draws every
note; with 100,000 notes that is stutter and memory churn.

**Fix:** borrow the clip, and draw only as many notes as the overview's width can show.

### - [x] 198. The Plug-Ins browser reads and parses the plug-in list from disk every frame (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. `plugins::list` keeps the list in memory after its first read; a scan replaces it.

`src/plugins.rs:274`: `rows_for` runs every frame (`src/browser.rs:1128`) and calls `plugins::list()` (a file read and JSON parse) and `plugin_labels`, which lower-cases every name against every other name: about 4 million string allocations a frame with 2,000 plug-ins, so the interface stutters. If the list file can't be read or written, `scan_hosted` and `save_list` (an atomic write and sync) run every frame instead. The same pattern as #75.

**Fix:** cache the list and labels in the App, and refresh them only after a scan or rescan.

### - [x] 259. Dragging a clip envelope's last point can crash AbleCraft (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:27 UTC, commit `53c9200` (part 6a, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `max`/`min` instead of `clamp`.

`src/detail.rs:1223`: for the last point `hi` is the envelope length and `lo` the previous point's beat, but points past the end are never trimmed, so `lo > hi` after the clip is shortened or the unlinked Envelope Length is dragged down (`:1091` allows 1 beat), and `f64::clamp` panics. On a 4-beat clip with points at 3 and 3.5, shorten it to 2 beats and drag the last point: AbleCraft crashes and unsaved work is lost.

**Fix:** use `x.max(lo).min(hi.max(lo))`, as `model::move_warp_marker` does, or trim and sort envelope points when the length changes.

### - [x] 260. Dragging an automation point crashes on a Set with points out of order or NaN (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:27 UTC, commit `53c9200` (part 6a, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `max`/`min` instead of `clamp`; `Song::fix` drops non-finite points and sorts every automation lane and clip envelope.

`src/arrange.rs:856`: `snap(..).clamp(lo, hi)` takes `lo` and `hi` from the neighbouring points, and `Song::fix` never sorts `track.auto` or drops non-finite points, so a hand-edited or hostile Set with a Volume lane at beats [8, 4, 12] (or a NaN beat) makes `f64::clamp` panic when a point is dragged. Breaks the rule that a file must never crash AbleCraft.

**Fix:** sort lanes and drop non-finite points in `Song::fix`, and use `.max(lo).min(hi.max(lo))` here.

### - [x] 261. Edit > Delete from the menu deletes the whole clip while notes are selected (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:27 UTC, commit `53c9200` (part 6a, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The menu's Delete removes the selected notes while the note editor is open, as Cut does.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #331.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #331

`src/app.rs:2618`: clicking the menu bar sets `pr_focus` to false (`src/detail.rs:2366`), so `delete_selected` skips the notes and removes the clip. Commit `686a37a` fixed this for Cut (#157) but not for Delete (`src/menus.rs:417` and the `edit.delete` command). Undo brings the clip back.

**Fix:** in the menu's Delete and `edit.delete`, call `delete_selected_notes()` first while the note editor is open, as Cut does.

### - [x] 277. Delete or Cut from an arrangement clip's menu crashes AbleCraft (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The clip loop reads each clip with `get` and stops when one is gone.

`src/arrange.rs:494`: the clip loop runs `for ci in 0..arrangement.len()` with the length taken once, and the menu (`:661`, `:673`) removes clip `ci` inside the loop, so a later pass indexes past the end. With clips 0, 1 and 2 on a track, Delete on clip 0 panics at `arrangement[2]`; unsaved work is lost. egui's `Popup::show` runs the menu inline, in the middle of the loop.

**Fix:** record the menu's action and apply it after the loop, or use `get()` at the top of each pass.

### - [x] 278. Deleting or ungrouping a track from Session View's name plate crashes AbleCraft (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The track menu's Cut, Duplicate, Delete, Group, Ungroup and group moves wait until the frame is drawn (`App::after_frame`).

`src/session.rs:275`: `cols` is built before the loop, and `track_header` (`:257`) runs `track_menu`, which deletes or ungroups at once; later passes index `self.song.tracks[ti]` with old indices (`:275`, `:296`, `:303`). Deleting a return from its header does the same at `:526`. Four visible tracks, Delete on track 1: `tracks[3]` panics.

**Fix:** defer the menu's structural changes until the view is drawn, or rebuild `cols` and use `get()`.

### - [x] 279. Deleting a scene from its menu crashes AbleCraft when a row below is visible (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). Insert Scene and Delete Scene from the scene menu wait until the frame is drawn (`App::after_frame`).

`src/session.rs:1305`: the loop at `:566` runs to the `n_scenes` counted before drawing, `delete_scene` runs inside the menu (`:1356`), and the next `scene_slot` indexes `self.song.scenes[s]` past the end. Eight scenes on screen, Delete scene 3: `scenes[7]` panics.

**Fix:** defer the deletion until after the loop, or use `scenes.get(s)` and return early in `scene_slot`.

### - [x] 280. Deleting a locator or time signature change from its menu crashes AbleCraft (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The locator and time signature loops read with `get` and stop when an item is gone.

`src/arrange.rs:1199`: `for li in 0..self.song.locators.len()` fixes its range and the menu removes `locators[li]` (`:1257`), so a later pass reads out of range; Delete Time Signature Change (`:1290`) does the same to `sig_changes` (`:1266`). Three locators, Delete the first: `locators[2]` panics.

**Fix:** apply these deletions after their loops, or use `get()` and stop when the item is gone.

### - [x] 281. MIDI clock, mapped knobs and control surfaces flood the undo history (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 18:47 UTC, on top of commit `20a6dd8`. MIDI clock tempo goes through `tempo_outside_history`; changes from MIDI-mapped controls and control surfaces are kept as one undo step once they have been still for 0.6 s (`controller_edit_at`, `CONTROLLER_IDLE`).

`src/app.rs:5199`: external MIDI changes the Set through `changed()`, which commits an undo step on every frame. MIDI clock tempo (`:5199`–`:5201`), mapped CCs via `set_mapping_value` (`:5535`–`:5788`) and Mackie faders in `surface_act` (`:5234`) each add a stream of steps; a 3-second knob sweep makes about 180, pushing the person's edits out at the 100-step limit and clearing Redo. The comment at `:1606` says outside tempo changes shouldn't be undo steps, but only the network and Tempo Follower use `tempo_outside_history`.

**Fix:** send MIDI clock tempo through `tempo_outside_history`, and gather controller and surface moves into one step committed after the input has been idle briefly.

### - [x] 283. Clicking the beat ruler while playing skips note chasing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)
- **Re-checked:** 2026-12-05 13:01 UTC, still present (targeted review of the song model and editing)
- **Fixed:** 2026-12-05 16:05 UTC, on top of commit `07a31e6`. A ruler click while playing calls `locate`, which chases.

`src/arrange.rs:1092` sets `engine.beat` directly instead of calling `locate()`, unlike `set_position`, `jump_locator` and scrubbing. A long note at the new place doesn't sound, and the old chord rings on to its old end times.

**Fix:** call `self.engine.lock().locate(b)`.

### - [x] 289. Settings > Plug-Ins reads the plug-in list from disk every frame (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. Settings > Plug-Ins counts the list `plugins::list` keeps in memory (see #198).

`src/dialogs.rs:716` calls `plugins::list().len()` every frame, a file read and JSON parse (`src/plugins.rs:238`), or a whole `scan_hosted` when the file can't be read. #198 in a second place.

**Fix:** cache the count or list in the App and refresh it after Rescan, Add Folder or Remove.

### - [x] 290. With Settings open, the interface takes the engine lock several times a frame (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 16:11 UTC, on top of commit `4c07b09`. Settings reads the sample rate and the recording latency from the read-only view (`rv.sr`, `rv.rec_latency`), and hands the clock ports to the engine only when a Sync toggle changes.

`src/dialogs.rs:361` (sample rate), `:377` (`rec_latency`) and `apply_clock_ports()` at `:515` (`src/app.rs:5435`) lock every frame. The same pattern as #82, in places #82 doesn't list.

**Fix:** read `self.rv.sr`, keep the latency in the read-only view, and call `apply_clock_ports` only when a Sync toggle changes.

### - [x] 294. The test tone's audio is freed on the audio thread (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Fixed:** 2026-12-08 01:46 UTC, on top of commit `394002a`. The app keeps a handle to the test tone's audio (`App::test_tone_keep`), so the engine letting go of it frees nothing in the audio callback.

`src/dialogs.rs:878`: `test_tone` hands the engine the only `Arc` to its audio, and the engine drops it (`src/engine.rs:3354`), freeing about 270 KB in the callback. Browser previews avoid this because `browser_wave` keeps a reference.

**Fix:** keep a clone of the Arc in the App, or have the engine hand finished previews back.

### - [x] 295. Dragging the time signature denominator from 32 or 64 jumps elsewhere (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 16:33 UTC, on top of commit `4c07b09`. The control bar's and the Clip panel's denominator drags step through 1, 2, 4, 8, 16, 32 and 64, so 32 and 64 are no longer taken for 4.

`src/controlbar.rs:467`: the list is `[1, 2, 4, 8, 16]` and `position(...).unwrap_or(2)` treats 32 or 64 as 4, so 7/32 steps to 7/8 or 7/2; `src/clippanel.rs:487` is the same.

**Fix:** add 32 and 64 to both lists, or find the nearest entry.

### - [x] 318. Edit > Delete deletes leftover selected notes instead of the track or clip just picked (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). Edit > Delete deletes notes only when the note editor had the focus when the menu opened (`pr_focus_before_menu`).
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #331.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #331

`src/menus.rs:418`: Edit > Delete now deletes selected notes whenever the Clip View is open, without the `pr_focus` check `delete_selected` uses (`src/app.rs:2651`). That check exists so leftover notes are not deleted in place of what the person just picked. Example: select notes in a clip, click a track header or another clip, then choose Edit > Delete: the old notes are deleted and the track or clip stays.

**Fix:** delete notes only when the note editor last had focus, e.g. keep `pr_focus` from before the menu opened and test it here.

### - [x] 327. `Song::fix` now checks every note and lane on every frame with a pending edit (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). The per-note and per-point cleanup moved to `Song::sanitize`, run when a Set comes in, for assistant edits and after edits made with the pointer up; `fix` (every drag frame) no longer does it.
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). Completed by #335.
- **Reopened:** 2026-12-04 12:39 UTC: the review of the fixes in `56a9cb3` found the fix incomplete, see #335

`src/model.rs:2506`: `Song::fix` now goes through every note of every clip and sorts every automation lane and envelope, and `settle_edits` calls it on every frame with a pending edit, every frame of a drag included. Not measured: in a big Set (the stress Set's 128x64 clips) this may take milliseconds per frame, so a fader drag stutters.

**Fix:** do the full cleanup when a Set, preset or MCP edit comes in, not in the per-frame settle path.

### - [x] 331. Edit > Delete with notes selected deletes the whole clip again (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The note editor keeps its focus through clicks on the menu bar and in open menus (`menu_bar_rect`, popup layers), and Edit > Delete reads that focus.

`src/menus.rs:284`: the new check `ui.ctx().any_popup_open()` reads this pass's open popups, which egui clears at the start of the pass and fills only as popups are shown. `menu_bar` runs first in the frame, so the check is always false and `pr_focus_before_menu` copies `pr_focus` every frame. The click that opens the Edit menu makes `src/detail.rs:2376` clear `pr_focus`, so on the next frame the saved value is false too. Example: select notes in the note editor, open Edit, choose Delete: `delete_selected()` deletes the whole clip (#261 and #318 again).

**Fix:** read the previous pass (`ctx.prev_pass_state`, or `egui::Popup::is_any_open`/memory), or remember `pr_focus` at the moment a press lands outside the note editor instead of copying it every frame.

### - [x] 363. The first plug-in folder change of a session rescans the old folders (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 12:33 UTC, commit `db0b913` (targeted review of `mcp`, `mcp_live`, `netsync`, `midi_in`, `plugins`)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. `set_folders` marks the hosts configured (`CONFIGURED`), so a later `configure()` never puts the saved (old) folders back over a change not saved yet.

`src/plugins.rs:54`: `set_folders` sets the hosts' paths, then `scan_hosted` calls `allow_hosting`, which runs `configure()` for the first time; `configure()` reads `Prefs::load()` from disk, where the change is not saved yet, and calls `set_folders` again with the old folders. After a fresh start, removing D:/OldPlugins in Settings > Plug-Ins still scans it and writes its plug-ins to `plugin-list.json`, and the browser shows them until the next rescan.

**Fix:** have `set_folders` mark `configure`'s OnceLock as done (or call `configure()` first), so a later `configure()` never overwrites folders set on purpose.

### - [x] 406. A clip drag moves whichever clip now sits at the dragged clip's old index (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)
- **Fixed:** 2026-12-06 15:28 UTC, on top of commit `d1496dd`. A clip drag follows the clip by its id (`ArrMove::clip`) and ends when it is gone; no direct track indexing before that check.

`src/arrange.rs:735`: ArrMove holds a raw (track, idx) pair and checks only `idx < len`. Delete, Cut or a mapped command during the drag (none is blocked) remove the dragged clip, and the rest of the drag moves the next clip; lines 730 and 745 index `self.song.tracks[track]` directly, which panics if the track list shrinks.

**Fix:** follow the dragged clip by its id, use `get`, and end the drag when the clip is gone.

### - [x] 410. A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. A Ctrl+drag on notes let go where it began takes its copies away again and picks the notes it started from.

`src/detail.rs:2211`: the copies are added at drag start and nothing removes them on a release that didn't move, unlike the arrangement's copy-drag (`src/arrange.rs:901`–912); the instrument then gets doubled note-ons and overlapping note-offs.

**Fix:** on release of a copying note drag with no movement, remove the copies the same way.

### - [x] 414. With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. Tap to start waits for two taps at least, so a 1/x signature doesn't start at the old tempo on the first tap.

`src/app.rs:2281`: the check `tap_times.len() >= sig_num.max(1)` is true on the first tap when the signature is 1/4, before any tempo is measured.

**Fix:** require at least two taps (or sig_num + 1) before starting.

### - [x] 415. View > Zoom In makes the interface smaller on a display scaled above 100 % (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. View > Zoom In and Zoom Out step from the setting (`prefs.ui_scale`), as Ctrl+= does, not from the window's zoom factor that holds the system's scaling.

`src/menus.rs:676`: the menu starts from `ctx.zoom_factor()`, which `apply_zoom` sets to ui_scale divided by the system scale, and saves that ± 0.1 as the new ui_scale; Ctrl+= (`src/command_run.rs:111`) correctly starts from `self.prefs.ui_scale`. At 150 % Windows scaling, Zoom In sets 0.767 and the interface shrinks to 77 %, saved; Zoom Out makes it larger.

**Fix:** use `self.prefs.ui_scale ± 0.1`, as the keyboard command does.

### - [x] 421. The Clip panel's Start, End, Position and Length can show an impossible sixteenth (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 16:33 UTC, on top of commit `4c07b09`. The Clip panel's Start, End and Position show whole sixteenths through `widgets::bbs_parts`, as the bar counter does (0.875 beats is 1.1.4, 3.99 is 2.1.1).

`src/clippanel.rs:363`: each field floors the beat and then rounds the fraction (`(rem.fract() * 4.0).round()`, at `:365`–367, `:385`, `:450`–453, `:470`), so 0.875 beats shows '1. 1. 5' and 3.99 shows '1. 4. 5' instead of '2. 1. 1'. `widgets::bbs_parts` was written to avoid this.

**Fix:** format with `crate::widgets::bbs_parts` / `fmt_pos` (and the length variant).

### - [x] 424. An effect added to an empty drum pad names its chain after the wrong note (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. An effect added to an empty drum pad names its chain after the pad's note (`KIT_BASE_NOTE + i`).

`src/kitview.rs:535`: the fallback name is `note_name(i as u8)` with i the pad index, not the pad's note `KIT_BASE_NOTE + i`, so '+ Add Pad Effect' on pad C1 titles the effect 'C-2 · Reverb'.

**Fix:** `note_name(crate::fx::KIT_BASE_NOTE + i as u8)`.

### - [x] 425. The drum pad panel's Volume knob jumps a quiet pad up and can store a macro's value (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. The drum pad panel's Volume knob covers -70 to +12 dB, as the chain list, and starts from the pad's own setting, not a macro's.

`src/kitview.rs:602`: the knob covers −36…+12 dB while the chain list allows −70…+12, so a pad at −60 dB jumps to about −36 dB when nudged; the knob also starts from `kit_pad_mix` (the macro-moved value), so turning it writes that into the pad's own setting.

**Fix:** give the knob the chain list's range and start it from the pad's own setting (`mix_of`).

### - [x] 426. The metronome popup's Volume goes to 200 %, Settings' slider only to 150 % (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-07 16:33 UTC, on top of commit `4c07b09`. Settings' metronome volume slider goes to 200 %, as the metronome popup does.

`src/controlbar.rs:531`: a level above 150 % set in the popup shows in Settings > Record, Warp & Launch as the slider pinned at its end, and can't be set from there.

**Fix:** use one range in both places.

### - [x] 443. A quick drag on an MPE point can add a new point instead of moving it (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-07 17:16 UTC, on top of commit `4c07b09`. A quick drag on an MPE point grabs the point under the press (`press_origin`), not where the flick has taken the pointer.

`src/mpe.rs:131`: `drag_started()` looks for the nearest point at `interact_pointer_pos()`, where the pointer is once the drag starts, not where it was pressed; after a fast flick of more than 8 px a second point is added and dragged and the original stays.

**Fix:** look for the nearest point at `ui.input(|i| i.pointer.press_origin())`.

### - [x] 448. The MPE tab builds a curve for every note with expression each frame, visible or not (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-07 16:11 UTC, on top of commit `4c07b09`. The MPE tab draws a note's pitch curve only when the note is in view.

`src/mpe.rs:53`: a 17-point Vec and line shape per note per frame, including notes outside the view, so a clip with thousands of MPE-recorded notes slows the window.

**Fix:** skip notes outside `top`, and reuse one point buffer.

### - [x] 423. Dragging a rack from the browser into a chain nests a rack inside a rack (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-06 13:44 UTC, on top of commit `d1496dd`. A rack or kit dropped from the browser onto a rack's chain is refused, as the Add Device menu leaves them out.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/rackview.rs:454`: the chain's Add Device menu leaves racks out on purpose (`filter(|i| i.id != "rack")` at `:423`), but the drop rules out only samples, clips, templates and Set files, so 'Audio Effect Rack' dropped on a rack's device area goes into the selected chain.

**Fix:** refuse items whose device is a rack (or a kit), as the menu does; check how the engine and panel handle a rack two deep (#152).

### - [x] 171. Stretch ×2 or /2 leaves the loop and markers behind (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/clippanel.rs:889`: stretching the whole clip scales its length and notes but not the loop
start, start and end markers or envelopes. A clip looping 4–8 stretched /2 loops a sliver; ×2 loops
4–16 with the notes at 8–16.

**Fix:** scale the loop start, markers and envelope points by the same factor.

### - [x] 197. The MPE tab freezes the window on a Set with a time signature of 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 15:30 UTC, on top of commit `07a31e6`. The MPE tab's bar step is at least a sixteenth and its lines are counted; `Song::fix` repairs a 0 signature (#58).
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/mpe.rs:34`: `clip_bar_len` returns `bar_len()`, which is 0 when `sig_num` is 0, so `b += bar` never moves and `while b <= len` never ends. `Song::fix` does not repair a 0 signature (#58). Open a hand-edited or foreign Set with `sig_num: 0`, select a MIDI clip and open Clip View > MPE: the window stops answering and unsaved work is lost. A different trigger from #28's huge length.

**Fix:** `let bar = self.song.clip_bar_len(nc).max(1.0/16.0)`, cap the number of lines, and clamp the signature in `Song::fix` (#58).

### - [x] 420. Options > Edit Key Map opens Settings every time, even when turning Key Map off (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-05 18:47 UTC, on top of commit `20a6dd8`. Edit Key Map from the menu toggles the mode only (`toggle_map_mode`), no Settings jump.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/menus.rs:840`: it also leaves `map_sel` set, while Ctrl+K (`src/command_run.rs:309`) and the control bar's Key button only toggle the mode; turning it on puts Settings over the controls about to be clicked. Edit MIDI Map just above (`:837`) still leaves Key Map on (#179).

**Fix:** call the same `toggle_map_mode(true/false)` from both menu entries and drop the Settings jump.

### - [x] 170. Rack macro mappings move to the wrong chain or device (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: it was covered only by tests that would also pass without the fix, or by reading; it needs a test that fails without it.

`src/rackview.rs:259`: Duplicate Chain inserts the copy after the original without shifting the
macro mappings on later chains (Delete Chain does shift them), and Add Device (`:446`) and a browser
drop (`:461`) put MIDI effects at the front without shifting the device numbers. A macro on chain
B's filter ends up moving the copy's device; a macro on a Reverb ends up on the Synth.

**Fix:** when a chain or device is inserted, raise the chain and device numbers of every mapping at
or after the insert point.

### - [ ] 499. An MPE point drag can move a point on another note when the picked note changes mid-drag (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:05 UTC, commit `fa46c86` (medium review of part 2, network, MCP and MIDI)

`src/mpe.rs:120`: the grab is stored per lane (`Id::new(("mpe_grab", l))`) and holds only a point index, so if the picked note `k` changes during the drag (an assistant's `select`, an undo, another selection) the next frames call `expr.set(l, i, ...)` on the newly picked note's point `i`. Dragging note 3's Pitch point 1 while an MCP edit moves the selection to note 0 keeps moving note 0's point 1.

**Fix:** Store the note (index, or clip and note id) with the grab, and stop the drag when it no longer matches `k`.

### - [ ] 509. A second, different file dialog asked for in the same frame is silently dropped (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:16 UTC, commit `0aa8013` (medium review of part 3, files)

`src/filedlg.rs:213`: `ask_files` keeps one `LAST_ASK` frame number per thread and returns early for any request in the same frame. It was meant to stop a dialog body laid out twice from asking twice, but it also drops a different dialog: a keyboard shortcut and a button click in one frame, or two device panels' Load buttons handled in one pass, show only the first dialog, and the second action does nothing without a word.

**Fix:** Key the guard on the request (the dialog's title, filter or kind with the call site), or remove duplicates in the queue instead of by frame.

### - [ ] 526. Dragging a Multi Sampler zone's End to 0 s makes it play the whole sample (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/zoneview.rs:188`: the End handler stores `(en * sr) as usize`, which is 0 when End is 0 (or under one frame), and `z.end == 0` means 'to the sample's end' everywhere else (`slice_zone`, `src/multisamp.rs:326`, the End field's own read-back on line 186). Dragging End all the way left shows the full duration again and the zone plays the whole file.

**Fix:** Keep a dragged End at least `z.start + 1` frames, and write 0 only when it reaches the duration.

### - [ ] 527. A zone's Start and End fields can cross, leaving a zone that plays one frame (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/zoneview.rs:181`: Start's range goes up to the duration whatever End is, and End's goes down to 0 whatever Start is. With End at 0.5 s, dragging Start to 1.0 s shows Start 1.0 / End 0.5, and the engine plays a 1-frame part (`src/multisamp.rs` forces `e0 = max(z.end, s0 + 1)`): a click.

**Fix:** Limit Start to 0..=End and End to Start..=duration, or swap them when they cross.

### - [ ] 528. The Tuner names octaves one higher than the rest of AbleCraft (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/devview.rs:358`: the Tuner uses `div_euclid(12) - 1`, so MIDI 60 reads C4, while `widgets::note_name`, the MIDI Monitor (line 133) and the zone keyboard use `p / 12 - 2`, so MIDI 60 is C3. Playing middle C with the Tuner and a MIDI Monitor open shows C4 in one and C3 in the other.

**Fix:** Use `crate::widgets::note_name(note as u8)` or the same -2 offset.

### - [ ] 529. Drawing the waveform of audio with no frames crashes AbleCraft (High)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/kitview.rs:591` (and `src/controlbar.rs:1072`, `src/grainview.rs:195`, `src/zoneview.rs:296`, `src/browser.rs:1843`, `src/detail.rs:793`): the waveform loop indexes `data.peaks[... .min(n - 1)]` with `n = peaks.len().max(1)`, so with no frames `peaks` is empty and `peaks[0]` panics. `load_audio` refuses empty files, but `AudioData::new` accepts empty channels (recordings, renders, consolidates): a pad or clip whose sample is a recording stopped at once crashes the UI thread when its waveform is drawn.

**Fix:** Skip drawing when `data.peaks.is_empty()`, or use `peaks.get(i)`, in all six places.

### - [ ] 530. Removing a drum pad's effect indexes the edited kit with positions found in the old one (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/kitview.rs:544`: the chain `ci` and device `k` are found in the old device `d` and then used on the edited copy `nd`. If `nd.chains` changed earlier in the same pass (an effect added that pushed a new chain, a chain removed elsewhere in `kit_rack`), `nd.chains[ci].devices.remove(k)` removes from the wrong chain or panics out of range.

**Fix:** Find the chain again in `nd` (key_lo == key_hi == the pad) before removing, and check `k` against its device count.

### - [ ] 531. Velocity Ramp uses the old values on the frame they are dragged or reset (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/clippanel.rs:1305`: the ramp loop uses `ra`/`rbv`, read before the drag, instead of `na`/`nb`, so double-clicking the first value to reset it and clicking Ramp in the same frame gives the notes the old range.

**Fix:** Use `na` and `nb` in the ramp calculation.

### - [ ] 532. The Generate picker marks no entry when a clip stores an index past the end (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/clippanel.rs:1131`: the picker highlights `k == gi` with the raw `gi`, while the label and the tool used come from `gi.min(gens.len() - 1)`. A clip whose `tool_get("gen")` is [9] with 4 generators shows 'Stacks' with nothing marked in its menu.

**Fix:** Clamp `gi` once when reading it and use that everywhere.

### - [ ] 533. After slicing or deleting a zone, the zone count under the editor is out of date for a frame (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/zoneview.rs:223`: `zone_name` uses the `n` read before the splice or removal, so slicing one zone into 16 at 1/16 shows 'Zone 1 of 1' until the next frame.

**Fix:** Use `nd.zones.len()` when building `zone_name`.

### - [ ] 534. The browser's Back and Forward keep Show Similar Files and the old folder lists (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/browser.rs:355`: `browser_back` only sets `browser_cat` and clears the tags; unlike `browser_go` it doesn't clear `browser_similar` or `browser_similar_job` and doesn't call `refresh_folders`. After Show Similar Files in Samples, Back to another section leaves the similar-files filter or job over that section's list.

**Fix:** Clear the similar state and call `refresh_folders` in `browser_back` too, as `browser_go` does.

### - [ ] 535. A saved thread count above this computer's cores shows no choice in Settings but stays in use (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/dialogs.rs:406`: the Processing threads picker offers values up to `cores.max(2)` only, so settings saved with 32 threads opened on a 4-core laptop show nothing picked while 32 threads are still asked for.

**Fix:** Always offer the current `prefs.threads`, or clamp it to the largest entry offered.

### - [ ] 536. Settings re-applies the performance settings every frame it is shown (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/dialogs.rs:417`: `self.prefs.apply_performance()` runs every frame the Settings page is open, not only when threads, effect resting or denormal flushing changed, so with the Audio page open the thread and denormal settings are applied 60 times a second.

**Fix:** Call it only when `pick`/`toggle` returned true for one of those settings.

### - [ ] 537. The craft theme's JSON is rebuilt before every frame (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:44 UTC, commit `48cc10c` (medium review of part 6b, interface panels and dialogs)

`src/craftui.rs:128`: `craft_theme()` is called from `root_input` before every pass and always formats the whole theme JSON (23 colour lookups, about 1.5 KB) before checking its cache, which only skips the parse.

**Fix:** Key the cache on `theme::current()` with the brightness and saturation, and build the JSON only when that key changes.

### - [ ] 538. Recording, Duplicate, Copy to Arrangement and copy-drags can leave two clips playing over each other on one lane (#405 again) (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:6148`: Paste and a plain clip move cut away what lies under the new clip (`replace_range`, `land_arr_clip`), but these paths only push a new clip: `place_audio_takes` with take lanes hidden (`src/app.rs:6148`), `duplicate_selected` for arrangement clips (2859), `clip_to_arrangement` (2879), `record_into` making or growing a four-bar Recording clip (194/212), and a copying drag let go away from where it started (`src/arrange.rs:994-1005`). Recording bars 3-5 over a clip at bars 1-8 with take lanes off leaves both playing at bars 3-5; Duplicate on a clip at bars 1-2 with another at 3-4 puts the copy on top of it.

**Fix:** Place the clip with `Track::replace_range(start, len, clip)` or call `land_arr_clip` in each of these paths, as `paste` does.

### - [ ] 539. After New or Open, tracks can show the old Set's lane heights and automation lanes (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:3687`: `lane_h`, `auto_show` and `peak_hold` are keyed by track uid, which are small per-Set counters, but `replace_song` and `fresh_set_view` never clear them. With track uid 3's lane dragged to 300 px and Automation Mode on in Set A, opening Set B, whose track also has uid 3, shows that lane 300 px tall with its automation lane, and Automation Mode reads as on.

**Fix:** Clear `lane_h`, `auto_show` and `peak_hold` in `replace_song` before the `.als` folded heights are put in.

### - [ ] 540. A clip dragged onto another track and then sideways moves the wrong automation (#161's fix doesn't cover it) (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/arrange.rs:829`: after a lane change the drag goes on with `arr_move_auto`, recorded from the source track's lanes (lane index, beat, value), and later moves call `move_clip_automation(dst, ...)`, which looks those records up in the destination's lanes, while the source track's points stay where the earlier moves left them. A clip on track 1 over a volume point (beat 4, 0.5), with track 2's lane 0 also having a point at beat 4 of 0.5, dragged onto track 2 and 2 beats sideways moves track 2's own point to beat 6 and leaves track 1's half-moved.

**Fix:** On a lane change, clear `arr_move_auto` (or record the destination's points again) so the records never apply to another track.

### - [ ] 541. A device's Move Left and Move Right can put an effect before the instrument, and add empty undo steps (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/detail.rs:174`: a plain `devices.swap` with no role check can put an audio effect before the instrument or a MIDI effect after it, against the order `put_device` enforces everywhere else, and the menu items (2873-2877) are always on, so Move Left on the first device still calls `changed()`. On a MIDI track with [Synth, Reverb], Move Left on Reverb gives [Reverb, Synth]: the reverb gets silence and the track's reverb is gone; Move Left on a first Synth adds an empty 'Change' undo step.

**Fix:** Refuse a swap that breaks the order (MIDI effects, then the instrument, then audio effects) with a notice, and grey out the items at the chain's ends.

### - [ ] 542. After inserting, duplicating or deleting a scene, the scenes below show a stray number beside their row number (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:2494` (and `delete_scene` at 2532, `duplicate_selected` at 2838): default scenes are named by their number (`Scene::new(format!("{}", at + 1))`) and `scene_slot` hides the name only when it equals the row number, but unlike track names in `add_track`/`delete_track` they are never renumbered. In a default Set with scenes 1-8, Insert Scene at row 2 makes the old '2' row 3, shown as '2' beside the number 3, and so on down.

**Fix:** Renumber scenes still named by their old number when rows shift, or keep default scenes nameless.

### - [ ] 543. Takes recorded at once on two tracks whose names clean up alike are written to one file, one over the other (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:6103`: `take_to_clip` builds the file name from the cleaned track name and a millisecond time stamp only, and `place_audio_takes` writes every track's take in one loop within the same millisecond, so names like 'Vox'/'Vox' or 'Bass/1'/'Bass:1' end up identical. Recording two armed tracks both named 'Vox' writes both to 'Vox Take <ms>.wav': the second overwrites the first and both clips play the second track's audio.

**Fix:** Add the track uid (or a counter) to the file name, or check the path doesn't exist yet.

### - [ ] 544. Notes recorded into a playing session clip land in the wrong place when its start marker or loop start isn't 0 (Medium)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:3602`: `record_note` takes the position as `(clock0 - ps.origin).rem_euclid(length)`, ignoring `start_marker` and `loop_start`, which `record_into` and the Clip View playhead (`clip_pos`) account for; the slot's progress bar (`src/session.rs:993`) uses the same formula and drifts the same way. In a 4-beat clip looping from beat 2, a note played once it has looped (playhead in beats 2-4) is written at elapsed % 4, elsewhere or outside what is heard.

**Fix:** Map the elapsed time through `crate::model::clip_pos` (or `record_into`'s start and loop logic), in both places.

### - [ ] 545. Insert Track with a group selected puts the new track between the group's header and its members (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:2393`: the new track goes at `i + 1` with `group` left None, unlike Paste Tracks, which puts it inside the group; `duplicate_track` for a group then computes `at = i + block.len()` assuming the members follow the header without a gap. Group 1 with members at 2-3: Insert MIDI Track puts an ungrouped track at 2 that reads as part of the group, and a later Duplicate of the group inserts the copy at 4, inside the original's members.

**Fix:** When the selected track is a group, insert after its last member (or put the new track in the group).

### - [ ] 546. Deleting an arrangement clip leaves the multi-clip selection naming other clips (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:2791`: `delete_selected` removes `arrangement[i]` but `sel.multi()` keeps (track, index) pairs, so pairs after `i` now name the clips that moved down; the cross-lane `ArrMove` remove (`src/arrange.rs:830`) does the same. With clips 0-2 Ctrl-picked, deleting clip 0 leaves (0,1) naming the old clip 2 and (0,2) out of range, and multi-clip note editing shows and edits the wrong clips.

**Fix:** Drop the deleted pair and shift that track's later indices down in `sel.multi_mut()`, or clear the multi-selection when an arrangement clip is removed.

### - [ ] 547. After Narrow or Widen Grid, the status line names the wrong grid (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/arrange.rs:1696`: `arr_grid_step` reports `grid_name(self.arr_grid())`, which knows only 1/16, 1/4, 1 Bar and 4 Bars, so 1/8 reads '1/4', 1/2 reads '1 Bar' and 2 or 8 bars read '4 Bars', while the lanes' corner label uses `grid_fraction` and is right. Narrow Grid from 1/4 says 'Grid: 1/4'.

**Fix:** Use `grid_fraction(self.arr_grid())` for the status text.

### - [ ] 548. With the computer MIDI keyboard on a non-QWERTY layout, some key mappings never fire and some note keys stop playing (Low)

- **Status:** Open
- **Found:** 2026-12-09 07:46 UTC, commit `af9fea6` (medium review of part 6a, interface main views)

`src/app.rs:6314`: the note keys and the letter shortcuts check the physical key position (`pkey`), but the key-mapping check (`plays_notes`) and the metronome/draw check (`free_key`, 6335) use the printed letter (`key`). On AZERTY, a control mapped to 'A' (QWERTY's Q position) never fires because 'A' counts as a note key, and mapping 'Q' (QWERTY's A position) fires and swallows the note that position plays.

**Fix:** Use `physical_key.unwrap_or(key)` in those two checks too.
