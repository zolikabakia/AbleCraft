# Code review findings: Tests and startup

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(122).md`](../ISSUES(122).md).

### - [x] 183. After a plug-in was loaded, a window error is lost and the exit code is 0 (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93`
- **Re-checked:** 2026-12-05 14:21 UTC, still present (targeted review of the rest of part 2)
- **Fixed:** 2026-12-05 21:13 UTC, on top of commit `20a6dd8`. A window error is logged before the exit, the log and printed output are flushed in `finish_without_teardown`, and the exit code is 1 on error.

`src/main.rs:304`: `finish_without_teardown()` ends the process with code 0 before `run_native`'s
result is returned or logged, and buffered log lines can be lost.

**Fix:** log the error and flush the logger first, and use a non-zero code on error.

### - [x] 688. Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 7, tests and the rest)
- **Fixed:** 2026-12-20 19:12 UTC, on top of commit 198319f3. A window launch starts the file log only after the single-instance claim (when it opens a window: first or beside), so a launch that hands its Sets to the running copy returns without turning the logs over; --mcp starts it only when it serves on its own, not as a bridge (logs_from_the_start decides the early start)
- **To verify:** cli_tests::only_runs_of_their_own_turn_the_logs_over (fails with the old early start for the window and --mcp); by hand with logs on: AbleCraft running, double-click a .ablecraft file, and ablecraft.log is not moved to .1

`src/main.rs:270`: `start_logging()` (console::install -> set_files -> attach_dir) runs for every Window-mode launch before `single::claim`, so a launch that only hands its Sets over (returning at line 432) rotates the logs; `--mcp` does the same when it only bridges (lines 300-302). The comment at 268-269 rules this out for --version and --export only. Example: logs on, AbleCraft running, double-click two .ablecraft files: ablecraft.log moves to .1 and .2, and a crashed run's log can be dropped.

**Fix:** Start logging only after `single::claim` returns First or Beside, and for Mode::Mcp only when it serves on its own.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the helper is proven (removing `Mode::Window | Mode::Mcp(_)` from `logs_from_the_start` fails the test), but the later `start_logging()` calls in `main()` are not covered by any test; the by-hand check with logs on is still needed.

### - [x] 840. A block quote that crosses a page break in the PDF manual gets a bar down most of the page, or none (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 14:40 UTC, commit `ce01cb8d` (Cycle 5 medium review, part 7)
- **Fixed:** 2026-12-22 22:43 UTC. Block quotes are set by `Layout::quote`: it measures the quote first (`count_lines`) and keeps it on one page when it fits on one (`need`), and draws a bar on each page it lands on, beside its lines there (the first page from where it starts, the last down to where it ends) (src/manual_pdf.rs).
- **To verify:** `manual_pdf::measure_tests::a_quote_near_a_page_break_has_its_bar_beside_its_lines` (a 3-4 line quote after 30 to 69 filler paragraphs: each page with its lines has a bar beside them and no other page has one; on the old code a split quote had no bar on its first page).

`src/manual_pdf.rs:543`: The check `(self.pages.len() - 1) == page || top > bottom` compares with the chapter's first page, not the page the quote started on, so `top` (old page) and `bottom` (new page) get mixed: on a chapter's first page a quote pushed to a new page gets a 2 pt bar from y=83 to y=759; on later pages it gets no bar.

**Fix:** Remember `self.pages.len()` before `flow` and draw the bar only when the page is the same; otherwise draw one bar per page, or `need()` the whole quote first. Test: a quote crossing a page break draws bars only over its own lines.

### - [x] 867. The random-edit fuzz builds Sets the app can never make (instruments on audio and group tracks) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-22 18:00 UTC, commit `5588ec64` (Cycle 6 medium review and duplicate-code check)
- **Fixed:** 2026-12-22 22:37 UTC. The fuzz's 'add a device' asks `place_for` where the device may go, as the app lets one be put: an instrument only on a MIDI track without one, after its MIDI effects; a MIDI effect only on a MIDI track, among the MIDI effects before the instrument; an audio effect after the instrument (group tracks take audio effects only); otherwise nothing is added (src/stress.rs).
- **To verify:** `stress::tests::the_fuzz_puts_devices_only_where_the_app_lets_them_go` (400 seeds of 30 fuzz edits from the demo Set: no instrument or MIDI effect on an audio or group track, at most one instrument per MIDI track with its MIDI effects before it; seed 0 gave 'Bass holds 2 instruments' on the old code).

`src/stress.rs:214`: `edit` case 4 inserts any kind from `kinds`, including instruments and MIDI effects, at any position on any track; `torture_edit` refuses this move and `sanitize` doesn't repair it, so the fuzz renders and round-trips impossible Sets (the reason #820 was fixed).

**Fix:** Filter kinds in `edit_fuzz` as `torture` filters effects, or pick only kinds that fit the track. Test: 400 seeds of `edit` leave no instrument on an audio/group track and at most one per MIDI track.
