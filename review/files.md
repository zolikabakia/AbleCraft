# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(50).md`](../ISSUES(50).md).

### - [x] 1000. An SFZ file with many #include lines naming a large file reads that whole file again for every line, even after the size budget is used up, so loading can hang for hours (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:24 UTC. with_includes takes an Includes budget (room, tries, cut): an include's file size is checked against what the limit leaves before it is read (one that can't fit is skipped unread); once the room is used up or INCLUDE_TRIES (256) lines have been tried, the rest are counted, not read, and said once as 'N more #includes (skipped: ...)'; an include that can't be used is named once however many lines name it. New text: that last line
- **To verify:** sfz::tests::many_includes_of_a_big_file_read_it_a_bounded_number_of_times (1,000 #include lines of an 8 MB sparse file: at most 16 reads, the instrument loads, the skips said in at most 3 lines; with the size check and the cut-off taken out it fails, 1,000 reads); the other SFZ tests and the full suite pass (1127)

`src/sfz.rs:333`: `with_includes` reads each included file in full with `read_sfz_text` (up to 64 MB each) and only afterwards checks `t.len() <= *room`; an include that no longer fits is still read first, then thrown away and added to `skipped`, and nothing limits how many include lines are tried. Example: a 1 MB main .sfz with about 60,000 lines of `#include "big.sfz"` beside a 60 MB big.sfz: every include after the first reads 60 MB (about 3.6 TB in all) and the missing list gets 59,999 entries.

**Fix:** Check the file's size (`metadata().len()`) against `*room` before reading and skip it unread when it doesn't fit; stop trying includes once `room` is 0 or after a fixed count (say 256); say the skipped ones once ('N more #includes skipped'). Test: 1,000 includes of a sparse big.sfz just under SFZ_LIMIT: a test-only read counter shows a bounded number of reads and `missing` holds a handful of entries (about 1,000 reads today).

### - [x] 1001. Export Portable Set doesn't name or freeze a track that uses a plug-in but holds no clips (live input or another track's output), and can say 'no track uses a plug-in' (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 03:30 UTC. One private missing::unfreezable(song) picks the chains a portable export can't freeze: group tracks, unfrozen tracks with no clips (live input or another track's sound), returns and Main; chains_not_portable (the closing message) and plugins_left_live (the question, #713) both use it, so such a track is asked about first and named after. Wording widened to match: the question ('return tracks, groups, Main or tracks without clips'), the closing message and the manual's Export Portable Set line. (This also gives #1010 its one selection for the two functions.)
- **To verify:** missing::portable_tests::a_portable_export_asks_about_a_track_with_a_plug_in_and_no_clips (an audio track playing another track's sound with a plug-in: named in the question, no file dialog yet, named in the closing list; with groups only it fails, []); a_portable_export_with_plug_ins_on_tracks_only_asks_nothing now gives its track a clip (a track the export freezes); full suite 1128

`src/missing.rs (tracks_to_freeze_in)`: `tracks_to_freeze_in` skips a track with a hosted plug-in but no clips, and #713's question (`plugins_left_live`) asks only about returns, groups and Main, so such a track is neither frozen nor named: the exported Set still needs that plug-in while the export says it plays without plug-ins. Found by the cycle 10 review; it may be old behaviour.

**Fix:** Count clip-less tracks with a hosted plug-in among those `plugins_left_live` names (they can't be frozen), so the person is asked before export. Test: a Set whose only plug-in sits on an audio track fed by another track's output: the export asks first and names it.
