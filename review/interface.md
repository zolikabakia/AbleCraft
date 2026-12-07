# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 66. The note editor copies the whole Set every frame when folded to the scale (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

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

### - [x] 68. Every save and autosave holds the audio lock while plug-ins give their state (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. The engine lock is taken for one plug-in at a time and let go between them (none at all without hosted plug-ins); plug-ins inside racks are found too. The JSON is still written on the interface thread.

`src/app.rs:3690` (`set_json_of`) holds the engine lock while it asks every hosted plug-in for its
whole state, then copies the Set, turns it into JSON and writes it on the interface thread.
Autosave does this every `autosave_secs`. With a few sample-based plug-ins whose state is several
MB, every autosave makes the audio click, and on a big Set the window freezes for the write.

**Fix:** take each plug-in's state with a short lock (or `try_lock`) and let go between plug-ins;
serialize and write a copy on a worker thread.

### - [ ] 71. Dragging a track header in Session View ignores groups (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:38 UTC, commit `98281ca`

`src/app.rs:2423` (`move_track`) moves one row: a group header moves without its tracks, a grouped
track can leave its group's range with its group still set, and the drop place counts raw track
numbers while the drag (`src/session.rs:921`) measures shown columns, which leave out folded tracks.
Dragging a folded group one column moves it in between its own children (as in #63).

**Fix:** move a group together with its tracks, update `t.group` (or forbid leaving the group), and
turn shown-column steps into track numbers.

### - [x] 74. Extract Chain on a return or main track deletes the chain (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). The chain is removed only when the new track was made; otherwise a note says why.

`src/rackview.rs:281`: only a rack on a regular track makes the new track, but
`drop_chain = Some(ci)` runs either way, so on a return or the main track the chain and its devices
are removed and nothing says why. Only Undo brings them back.

**Fix:** set `drop_chain` only when the new track was made; otherwise grey out the menu item or
show a note.

### - [ ] 75. The browser reads folders from disk every frame in Current Project and User Library (Medium)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/browser.rs:889`: with Places > Current Project open, `rows_for` lists up to three folder levels
of the Set's folder (`wav_files_in(dir, 400)`) on every frame, with no cache; Places > User Library
runs `create_dir_all` for every user folder every frame (`:664`). A Set in a big folder or on a
network drive makes the interface stutter.

**Fix:** cache the lists as `folder_items` does, and refresh them in `refresh_folders()`.

### - [x] 76. Show Similar Files freezes the window while it analyses every sample (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Fixed:** 2026-12-05 21:59 UTC, on top of commit `20a6dd8`. Show Similar Files gathers and compares on a thread of its own (`browser_similar_job`), with a 'Looking for similar samples...' note, and compares at most 5,000 samples (`SIMILAR_MAX`).

`src/browser.rs:1705`: Show Similar Files scans every Places folder and opens and analyses every
candidate before it returns, on the interface thread and with no cap. With a library of thousands
of samples the window stops responding until it is done.

**Fix:** run it on a worker thread with a progress note, and cap the candidates (or reuse cached
features).

### - [ ] 77. The Groove chooser reads every groove file every frame while open (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/clippanel.rs:520`: the menu calls `scan_dir` and `load_groove` on every file in
`User Library/Grooves` on each frame it is open, so with many grooves the menu lags.

**Fix:** build the list once when the menu opens, or cache it and refresh in `refresh_folders`.

### - [ ] 78. The Date Modified column asks the disk for every file's date every frame (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/browser.rs:1639`: every row is drawn each frame and calls `std::fs::metadata`, so a folder with
thousands of files makes thousands of file-system calls a frame; slow on network drives.

**Fix:** cache the dates per path, as `file_size` already does for sizes.

### - [x] 79. A rack's Auto Select fills the undo history while you play (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-05 18:47 UTC, on top of commit `20a6dd8`. Auto Select sets the shown chain in the Set and in the last kept step alike - no undo step, no unsaved mark.

`src/rackview.rs:50`: each time the playing chain changes, the code sets `nd.sel_chain` and
`*changed = true`, which becomes an undo step. Playing across key-split chains fills the history
with chain selections, pushing real edits out past the undo limit, and marks an untouched Set as
needing a save.

**Fix:** keep the auto-selected chain as view state, not as an edit.

### - [ ] 80. A very short fader jumps to +6 dB when pressed (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`

`src/widgets.rs:453`: when the fader is 8 points tall or less, its track height is 0 or negative;
with no pointer movement `0/0` is NaN, `clamp` keeps it, and `meter_db(NaN)` falls through to 6.0.
Squeeze the mixer and press a fader without moving: +6 dB.

**Fix:** skip the drag maths unless the height is above 1, and keep the old value when the result
is not finite.

### - [x] 81. The Rename dialog can rename the wrong clip or track if the Set changes (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Fixed:** 2026-12-06 15:28 UTC, on top of commit `d1496dd`. The Rename dialog closes, with a note, when an edit or undo from elsewhere changes the Set while it is open (`renaming_gen`), so OK never names what moved into its target's place.

`src/dialogs.rs:1090`: the dialog remembers its target by position (`ClipSel::Slot(t, s)`,
`TrackRef`). If tracks, scenes or clips move while it is open (an assistant's edit over MCP, or an
undo), OK names whatever is now at that position.

**Fix:** store the clip's, track's or scene's id and look it up again on OK, or close the dialog
when the Set changes.

### - [ ] 82. The interface takes the engine lock every frame to read the sample rate (Low)

- **Status:** Open
- **Found:** 2026-12-03 13:43 UTC, commit `98281ca`
- **Re-checked:** 2026-12-03 14:25 UTC, still present, and in more places: every device display reads `engine.lock().sr` (`src/detail.rs:578`), Session View locks once per visible empty slot of armed audio tracks (`src/session.rs:318`), and `audio_input_tick`, `grid_feedback` and the repaint check lock every frame (`src/app.rs:5559`, `:5590`, `:5342`, `:6994`) (second pass of part 6a)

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

### - [x] 158. Dropping a Set file on the window throws away unsaved changes (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Fixed:** 2026-12-04 05:42 UTC, in commit `686a37a`. Dropped Sets go through `Pending2::OpenPath`, which asks "Save changes?" first.

`src/app.rs:6432` (`handle_drop`) calls `open_path` directly, while File > Open and the browser ask
"Save changes?" first; `replace_song` also clears Undo. An hour of unsaved work is gone (only an
older autosave may remain).

**Fix:** `self.request(Pending2::OpenPath(p))` for dropped Set files.

### - [ ] 161. Moving an arrangement clip sweeps up automation it passes over (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:19 UTC, still present (targeted review of the main interface views)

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

### - [ ] 165. Automation points snap to the grid with Snap off (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/arrange.rs:1808`: `auto_lane_ui` has its own snap that ignores Snap to Grid, so new points land
on grid lines (while dragging them is free).

**Fix:** pass the view's snap setting into `auto_lane_ui`.

### - [ ] 167. Settings > Audio lists the system's inputs every frame (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/dialogs.rs:347` calls `list_inputs()`, which makes an audio host and lists every input device,
on each frame; the page also locks the engine twice a frame (`:361`, `:377`), and the MIDI page
calls `apply_clock_ports()` every frame (`:515`). The window stutters while the page is open.

**Fix:** list the inputs when the page opens (and on rescan), and read the sample rate and latency
from `self.rv`.

### - [ ] 168. The browser does work that grows with the square of the list, every frame (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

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

### - [ ] 175. Cycle Blend's view caches analyses by memory address (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/zoneview.rs:271` keys the analysis by the sample's pointer address: entries are never removed,
the analysis runs on the interface thread (a freeze per new sample), and a new sample at a freed
address shows the old sample's analysis.

**Fix:** keep the analysis with the audio data, drop it with the sample, and analyse off the
interface thread (with #49).

### - [ ] 176. Loading Cycle Blend's source B also fills an empty A (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/zoneview.rs:321`: Load... on B with no A also puts the sample in A, though the comment says A
stays as it is, so blending is a no-op until A is replaced.

**Fix:** leave A empty, or say so in the comment and the hint.

### - [ ] 177. A theme test races the other theme tests (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/craftui.rs:153` (`every_theme_makes_a_craft_theme`) changes the global theme and Look trims
without taking `theme::tests::turn()`, which the other theme tests take, so they fail at random.

**Fix:** take `crate::theme::tests::turn()` (made `pub(crate)`) at the start of the test.

### - [ ] 178. The status bar's clip overview copies the whole clip every frame (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`

`src/controlbar.rs:1055` clones the selected clip with all its notes each frame and draws every
note; with 100,000 notes that is stutter and memory churn.

**Fix:** borrow the clip, and draw only as many notes as the overview's width can show.

### - [ ] 198. The Plug-Ins browser reads and parses the plug-in list from disk every frame (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/plugins.rs:274`: `rows_for` runs every frame (`src/browser.rs:1128`) and calls `plugins::list()` (a file read and JSON parse) and `plugin_labels`, which lower-cases every name against every other name: about 4 million string allocations a frame with 2,000 plug-ins, so the interface stutters. If the list file can't be read or written, `scan_hosted` and `save_list` (an atomic write and sync) run every frame instead. The same pattern as #75.

**Fix:** cache the list and labels in the App, and refresh them only after a scan or rescan.

### - [ ] 202. While an assistant waits for a change, the interface takes the engine lock ten times a second (Low)

- **Status:** Open
- **Found:** 2026-12-04 05:02 UTC, commit `3c2e5d3` (part 2, second pass with no finding limit)

`src/mcp_live.rs:1001`: `live_snapshot` reads `self.engine.lock().playing` and `live_state` reads `rt.playing` and `rt.beat`; `mcp_logic` repaints every 100 ms during `wait_for_change`, so the interface and the audio callback wait on each other, which risks dropouts with small buffers. The same pattern as #82.

**Fix:** read `self.rv.playing` and `self.rv.beat`, as the rest of the snapshot already does with `self.rv.tracks`.

### - [x] 258. Saving erases the stored state of a hosted plug-in that isn't running here (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:27 UTC, commit `53c9200` (part 6a, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). A hosted plug-in with no running instance keeps the state it was saved with.

`src/app.rs:3713`: `set_json_of` sets `d.state = hosted_state(d.uid)` for every hosted device, now including those in racks and kit returns (the fix for #68). `hosted_state` is None when the engine has no instance: the plug-in isn't installed, hosting is off, or `fx::create` failed. A Set with a VST3 in an Instrument Rack, opened on a machine without that VST3, writes `state: null` on the next autosave or Ctrl+S; back on the original machine the plug-in starts at its default patch and the sound is lost.

**Fix:** keep the stored state when the engine has none (`if let Some(s) = rt.hosted_state(d.uid) { d.state = Some(s) }`), for top-level devices too.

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

### - [ ] 286. Narrow Grid from a 1-bar grid always jumps to 2 beats (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6a, full re-read)

`src/arrange.rs:1605`: in 2/4 it does nothing, and in 1/4 it widens the grid from 1 to 2 beats.

**Fix:** when `f == bar`, halve it, or pick the next fixed grid below `bar`.

### - [ ] 289. Settings > Plug-Ins reads the plug-in list from disk every frame (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/dialogs.rs:716` calls `plugins::list().len()` every frame, a file read and JSON parse (`src/plugins.rs:238`), or a whole `scan_hosted` when the file can't be read. #198 in a second place.

**Fix:** cache the count or list in the App and refresh it after Rescan, Add Folder or Remove.

### - [ ] 290. With Settings open, the interface takes the engine lock several times a frame (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/dialogs.rs:361` (sample rate), `:377` (`rec_latency`) and `apply_clock_ports()` at `:515` (`src/app.rs:5435`) lock every frame. The same pattern as #82, in places #82 doesn't list.

**Fix:** read `self.rv.sr`, keep the latency in the read-only view, and call `apply_clock_ports` only when a Sync toggle changes.

### - [ ] 294. The test tone's audio is freed on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)

`src/dialogs.rs:878`: `test_tone` hands the engine the only `Arc` to its audio, and the engine drops it (`src/engine.rs:3354`), freeing about 270 KB in the callback. Browser previews avoid this because `browser_wave` keeps a reference.

**Fix:** keep a clone of the Arc in the App, or have the engine hand finished previews back.

### - [ ] 295. Dragging the time signature denominator from 32 or 64 jumps elsewhere (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)

`src/controlbar.rs:467`: the list is `[1, 2, 4, 8, 16]` and `position(...).unwrap_or(2)` treats 32 or 64 as 4, so 7/32 steps to 7/8 or 7/2; `src/clippanel.rs:487` is the same.

**Fix:** add 32 and 64 to both lists, or find the nearest entry.

### - [x] 296. Deleting a chain above the selected one selects a different chain (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 6b, third pass)
- **Re-checked:** 2026-12-05 13:27 UTC, still present (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-06 14:23 UTC, on top of commit `d1496dd`. Deleting a chain above the picked one moves the pick up a place (deleting the picked one starts at its first device); deleting a zone picks the next one, or the last.

`src/rackview.rs:289`: Drop Chain only clamps `sel_chain`, so with C selected, deleting A selects B. Deleting the last zone (`src/zoneview.rs:241`) leaves the selection past the end and the zone editor disappears.

**Fix:** decrement `sel_chain` when `ci < sel_chain` (and reset `sel_in_chain`); clamp the zone selection after removal.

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

### - [x] 328. A menu action queued in the same frame as a dropped Set hits the new Set (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Fixed:** 2026-12-04 12:23 UTC, on top of commit `abcd2cd` (not yet committed). `replace_song` clears the queued menu actions.

`src/app.rs:7043`: deferred menu actions (`later`) run after `handle_drop` and the dialog windows in the same frame, and they hold track and scene index numbers. If a dropped Set replaces the song in that frame, a queued delete, duplicate or group acts on a track or scene of the newly opened Set. Example: choosing Delete from a track menu in the same frame a Set file is dropped deletes track i of the new Set.

**Fix:** run `later` before `handle_drop` and the windows, or clear it in `replace_song`.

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

### - [ ] 402. Cut on a Shift-selected block of clip slots copies one clip but deletes them all (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:4081`: `copy(true)` puts only the selected clip (the block's last corner) on the clipboard, then `delete_selected` empties every slot in `slot_block()` (lines 2629–2638). Shift-selecting six clips and pressing Ctrl+X leaves one on the clipboard; Paste brings back one, and only Undo brings back the rest.

**Fix:** copy the whole block when there is one, or make Cut delete only the slot that was copied.

### - [x] 404. Ungroup on a rack can stack several instruments on one track and drops the chain mix and macros (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)
- **Fixed:** 2026-12-06 13:44 UTC, on top of commit `d1496dd`. Ungroup is refused (the rack stays, with no undo step) when the track would hold more than one instrument, or instruments or MIDI effects on a non-MIDI track; when it goes ahead and the chains had a mix or the rack macros, a note says they are gone.

`src/detail.rs:162`: Ungroup (action 3) pours every device of every chain into the track in series without checks, and drops each chain's volume, pan and mute and the rack's macros. A layered instrument rack with a synth in each of two chains becomes synth A then synth B in series; B replaces A's sound. MIDI effects can land on an audio track the same way.

**Fix:** refuse Ungroup (or keep one chain) when the result would hold more than one instrument or not suit the track's kind, and warn that the chain mix and macros are lost.

### - [x] 406. A clip drag moves whichever clip now sits at the dragged clip's old index (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)
- **Fixed:** 2026-12-06 15:28 UTC, on top of commit `d1496dd`. A clip drag follows the clip by its id (`ArrMove::clip`) and ends when it is gone; no direct track indexing before that check.

`src/arrange.rs:735`: ArrMove holds a raw (track, idx) pair and checks only `idx < len`. Delete, Cut or a mapped command during the drag (none is blocked) remove the dragged clip, and the rest of the drag moves the next clip; lines 730 and 745 index `self.song.tracks[track]` directly, which panics if the track list shrinks.

**Fix:** follow the dragged clip by its id, use `get`, and end the drag when the clip is gone.

### - [ ] 407. Dragging a playing session clip to the empty area makes a new track and stops the clip (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:2549`: the new track has no engine entry yet, so `rt.tracks.contains_key(&du)` is false and the play state is not moved, while the source slot is emptied: nothing plays on the new track and the original track goes silent, though the comment says a moved clip keeps playing.

**Fix:** sync the engine first (`sync_engine_now`) when the target is a new track, then move the play state.

### - [ ] 410. A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/detail.rs:2211`: the copies are added at drag start and nothing removes them on a release that didn't move, unlike the arrangement's copy-drag (`src/arrange.rs:901`–912); the instrument then gets doubled note-ons and overlapping note-offs.

**Fix:** on release of a copying note drag with no movement, remove the copies the same way.

### - [ ] 412. Copied notes can be pasted into an audio clip, where they stay hidden but are saved (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:4194`: Paste for `Clipboard::Notes` pushes the notes into whatever clip is selected without checking `is_audio()`; the audio clip gains a notes list nothing shows or plays, written into the saved Set.

**Fix:** refuse (with a message) when the selected clip is audio, as the clip-paste path does.

### - [ ] 414. With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:19 UTC, commit `db0b913` (targeted review of the main interface views: `app`, `arrange`, `session`, `detail`, by risk)

`src/app.rs:2281`: the check `tap_times.len() >= sig_num.max(1)` is true on the first tap when the signature is 1/4, before any tempo is measured.

**Fix:** require at least two taps (or sig_num + 1) before starting.

### - [ ] 415. View > Zoom In makes the interface smaller on a display scaled above 100 % (Medium)

- **Status:** Open
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)

`src/menus.rs:676`: the menu starts from `ctx.zoom_factor()`, which `apply_zoom` sets to ui_scale divided by the system scale, and saves that ± 0.1 as the new ui_scale; Ctrl+= (`src/command_run.rs:111`) correctly starts from `self.prefs.ui_scale`. At 150 % Windows scaling, Zoom In sets 0.767 and the interface shrinks to 77 %, saved; Zoom Out makes it larger.

**Fix:** use `self.prefs.ui_scale ± 0.1`, as the keyboard command does.

### - [x] 419. Files added to a Places folder never appear until AbleCraft restarts (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-05 21:59 UTC, on top of commit `20a6dd8`. Opening a browser section from the sidebar (or clicking the open one again) forgets the scanned folders and file sizes (`refresh_folders`, now with `SIZES`), so files copied in from outside show up.

`src/browser.rs:238`: `FOLDER_CACHE` keeps each folder's scan for the session, and `refresh_folders()` runs only after AbleCraft saves a preset, template or groove; removing and re-adding the folder does not rescan it, and `file_size`'s SIZES cache has the same problem. WAVs copied into D:/Samples in Explorer are missing from Places, Drums and Samples.

**Fix:** drop the folder's entry when it is added or opened from the sidebar, or add a Refresh entry; invalidate SIZES with it.

### - [ ] 421. The Clip panel's Start, End, Position and Length can show an impossible sixteenth (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)

`src/clippanel.rs:363`: each field floors the beat and then rounds the fraction (`(rem.fract() * 4.0).round()`, at `:365`–367, `:385`, `:450`–453, `:470`), so 0.875 beats shows '1. 1. 5' and 3.99 shows '1. 4. 5' instead of '2. 1. 1'. `widgets::bbs_parts` was written to avoid this.

**Fix:** format with `crate::widgets::bbs_parts` / `fmt_pos` (and the length variant).

### - [x] 422. Extract Chain can make an audio track with MIDI effects, or a track with two instruments (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-06 13:44 UTC, on top of commit `d1496dd`. Extract Chain makes a MIDI track when the chain has an instrument or MIDI effects, and keeps a chain with more than one instrument in the rack, saying why.

`src/rackview.rs:268`: it makes a MIDI track only when the chain has an instrument, so a chain of [Arpeggiator, Chord] lands on an Audio track where they never get notes, and a chain with two instruments puts both on one MIDI track (as in #70 and #284).

**Fix:** make a MIDI track when the chain has any MIDI effect or instrument, and refuse or warn when it holds more than one instrument.

### - [x] 423. Dragging a rack from the browser into a chain nests a rack inside a rack (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)
- **Fixed:** 2026-12-06 13:44 UTC, on top of commit `d1496dd`. A rack or kit dropped from the browser onto a rack's chain is refused, as the Add Device menu leaves them out.

`src/rackview.rs:454`: the chain's Add Device menu leaves racks out on purpose (`filter(|i| i.id != "rack")` at `:423`), but the drop rules out only samples, clips, templates and Set files, so 'Audio Effect Rack' dropped on a rack's device area goes into the selected chain.

**Fix:** refuse items whose device is a rack (or a kit), as the menu does; check how the engine and panel handle a rack two deep (#152).

### - [ ] 424. An effect added to an empty drum pad names its chain after the wrong note (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)

`src/kitview.rs:535`: the fallback name is `note_name(i as u8)` with i the pad index, not the pad's note `KIT_BASE_NOTE + i`, so '+ Add Pad Effect' on pad C1 titles the effect 'C-2 · Reverb'.

**Fix:** `note_name(crate::fx::KIT_BASE_NOTE + i as u8)`.

### - [ ] 425. The drum pad panel's Volume knob jumps a quiet pad up and can store a macro's value (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)

`src/kitview.rs:602`: the knob covers −36…+12 dB while the chain list allows −70…+12, so a pad at −60 dB jumps to about −36 dB when nudged; the knob also starts from `kit_pad_mix` (the macro-moved value), so turning it writes that into the pad's own setting.

**Fix:** give the knob the chain list's range and start it from the pad's own setting (`mix_of`).

### - [ ] 426. The metronome popup's Volume goes to 200 %, Settings' slider only to 150 % (Low)

- **Status:** Open
- **Found:** 2026-12-05 13:27 UTC, commit `db0b913` (targeted review of the interface panels and dialogs)

`src/controlbar.rs:531`: a level above 150 % set in the popup shows in Settings > Record, Warp & Launch as the slider pinned at its end, and can't be set from there.

**Fix:** use one range in both places.

### - [ ] 443. A quick drag on an MPE point can add a new point instead of moving it (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)

`src/mpe.rs:131`: `drag_started()` looks for the nearest point at `interact_pointer_pos()`, where the pointer is once the drag starts, not where it was pressed; after a fast flick of more than 8 px a second point is added and dragged and the original stays.

**Fix:** look for the nearest point at `ui.input(|i| i.pointer.press_origin())`.

### - [ ] 448. The MPE tab builds a curve for every note with expression each frame, visible or not (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)

`src/mpe.rs:53`: a 17-point Vec and line shape per note per frame, including notes outside the view, so a clip with thousands of MPE-recorded notes slows the window.

**Fix:** skip notes outside `top`, and reuse one point buffer.

