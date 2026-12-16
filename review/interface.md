# Code review findings: Interface

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(44).md`](../ISSUES(44).md).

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
- **Note:** 2026-12-13 UTC. No test can tell the fix apart: the Ramp button is drawn before the two value fields, and one pointer can't click Ramp and drag or double-click a field in the same frame, so the old and new values are always equal when Ramp is clicked. Verify by reading in a review, or leave it as read.

`src/clippanel.rs:1305`: the ramp loop uses `ra`/`rbv`, read before the drag, instead of `na`/`nb`, so double-clicking the first value to reset it and clicking Ramp in the same frame gives the notes the old range.

**Fix:** Use `na` and `nb` in the ramp calculation.

### - [x] 603. Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:06 UTC, commit `74057b7` (medium review of part 2)
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. Plug-in keys are read from the system only when the window in front isn't one of AbleCraft's own (is_ablecraft_window: the main window, the Console, the second window).

`src/plugkeys.rs:22`: `own_other_window_in_front` returns true for any window of this process, so `plugin_keys_on` only sees that the main viewport isn't focused and reads the note keys from the system. Example: with a plug-in editor open, the person pops out the Console (View > Console > Pop Out) and types "saw" into its Find box; each letter is also read through `GetAsyncKeyState` and plays a note on the selected track.

**Fix:** check that the foreground window is one of the open plug-in editors (compare with the `plug_editors` handles), or exclude every egui viewport's window.

### - [ ] 639. Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)

`src/browser.rs:2102`: `start_similar` collects the core library's and every Place's samples, sorts them by path and cuts them to `SIMILAR_MAX` (5,000) with `truncate`, so every path that sorts late is dropped whatever its sound, even those in the chosen sample's own folder. Example: the core library is in C:\Users\X\AppData\Roaming\AbleCraft (about 4,000 items) and the Places are D:\Samples and E:\Loops (about 4,000 each). The cut keeps the C:\ and D:\ paths and drops all of E:\, so Show Similar Files on a sample in E:\Loops never lists its neighbours in the same folder.

**Fix:** put the target's own folder and the Places first, or take a fair share from each source, instead of an alphabetical `truncate`.

### - [ ] 640. Every Show Similar Files click starts a scan of up to 5,000 samples that can't be stopped (#76's fix) (Medium)

- **Status:** Open
- **Found:** 2026-12-16 19:31 UTC, commit `1b8de96` (medium review asked for of all parts)

`src/browser.rs:2091`: `start_similar` spawns a thread that scans every Place and runs `similar_samples` over up to 5,000 files. Leaving the section, going back or clicking again only drops the receiver (`browser_similar_job`); the thread still does all its work. Example: a person clicks Show Similar Files on five samples in a row, or opens it and leaves at once. Five threads each read and analyse about 5,000 WAVs at the same time, taking CPU and disk from audio and preview until all finish, and every result is thrown away.

**Fix:** give the job a cancel flag (an `Arc<AtomicBool>`), set when `browser_similar_job` is replaced or cleared and checked between files; or don't start a new job while one is running.
