# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES.md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 297 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 177 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 5 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 89 | Nothing to verify yet |
| Numbered findings | 568 | 297 fully verified (52 %) |

Separately:

- **The GitHub issues "Automated review: fix list (&lt;branch&gt;)":** one per branch, rewritten on every push
  to that branch by the Review workflow (`.github/workflows/review.yml`): clippy lints in the
  project's own code and known security holes in its dependencies (cargo audit). The tests run
  in the same workflow's `tests` job; their result is on the run's page, not in the issue. The
  report is also on each run's summary page. A deleted branch's issue is closed.

Overall the code is careful: the MCP server bounds every read and checks Host, Origin and a token,
MCP file access is confined to its folder, Network Sync packets are length-checked and their
numbers validated, and the screen reads meters without taking the audio lock. The findings in
the Work list are about failure paths, limits and the build pipeline.

## Instructions for code reviews

Every code review of this project (`/code-review`, a full read of a part, or a review by hand)
ends with **all of its findings written into this file and `review/`**, so they can be worked
on later. A
finding that is only in a chat, a pull request comment or a log does not count as recorded.

1. **Scope.** AbleCraft's own code: `src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`.
   Not `vendor/`. Read the files in full when asked for a full review, not only the latest changes.
2. **Report everything.** Run `/code-review` with `--max-findings all`, so no finding is cut by
   the default limit of 10.
3. **Known findings.** Before adding one, look for it in the Work list, and search `review/` for
   its file and line. A problem listed in `FIXED.md` that is back is a new finding whose title
   names the old number. If it is already here,
   don't add it again: update its **Re-checked** line (date, and "still present" or what changed).
   If it is gone from the code, set its status to "Fixed, not yet verified" with the date seen.
4. **New findings.** Each one gets:
   - the next free number (numbers are never reused or changed);
   - a row in the **Work list** below, under its category, with the higher priorities first;
   - a section in its category's file under `review/` (listed under the Work list), in this form:

     ```
     ### - [ ] N. What goes wrong, in a few words (Priority)

     - **Status:** Open
     - **Found:** YYYY-MM-DD HH:MM UTC, commit `abc1234` (which review)

     `src/file.rs:123`: what goes wrong, why, and a concrete example of it happening.

     **Fix:** what to change.
     ```
   A category that does not exist yet gets a new file in `review/` and a line in that list.
5. **Priority.** **High:** a crash, lost or damaged work, a security hole, or audio failing in
   normal use. **Medium:** a wrong result, dropouts or a freeze in a plausible case. **Low:** an
   edge case, a slow path or tidying. **Info:** by design, worth knowing.
6. **A review only reads.** It changes no code. A fix is its own change, asked for separately;
   when it goes in, tick the box, set **Fixed** with the date; once it is verified, move the
   finding to `FIXED.md` (see below).
7. **Update the progress table** when a part of the full review is done (date, commit, numbers).
8. **Commit `ISSUES.md`, `FIXED.md` and `review/` on a branch and open a pull request**; never push straight
   to `main`. Reviews read this file from `main`, so merge it before the next review.
9. **Keep this file short.** Reviews read only its first 150 KB, so full write-ups go in
   `review/`, never here; this file holds the rules, the progress and one Work list row per finding.

Project rules every review checks:

- A file from anywhere (a Set, preset, sample, SoundFont, SFZ, MIDI file) must never crash
  AbleCraft, hang it, or make it use up memory or disk.
- The audio thread never allocates, locks for long, waits, does file or network work, or panics.
- NaN and infinite values never reach the engine, the mix or a saved Set.
- Every change to the Set goes through Undo; ids stay unique and references follow inserts and
  deletes.
- Input from the network, MCP, MIDI or the command line is untrusted: limit sizes, counts and
  ranges.

What to look for in each area:

| Area | Look for |
|---|---|
| Audio engine | Allocation, locks, waiting or panics on the audio thread; data races; NaN, overflow, denormals, division by zero; unsafe code that isn't sound; loop and timing edges |
| Network, MCP, MIDI | Untrusted packets and requests: sign-in, Host/Origin, size and count limits, paths and links; damaged or huge MIDI data; plug-in loading; running commands |
| Files | Damaged, truncated or hostile files; huge sizes and counts; overflow and indexing; paths, network paths and links; half-written files losing a Set (write to a temporary file, then rename); export correctness |
| Instruments and effects | Work in `process` and `set_param` (both run on the audio thread); zero lengths and sample rates; NaN in feedback and filters; sample-rate changes; notes that never end; out-of-range settings |
| Song model and editing | Undo restoring exactly; stale ids and indices after inserting, deleting or moving; what `Song::fix` repairs; clip and note maths at zero, negative, NaN and huge values |
| Interface | Crashes from stale selections and non-ASCII text; NaN in drawing; loops sized by user data; disk, big copies or the engine lock every frame; edits that skip Undo |
| Tests and startup | Tests that cannot fail or fail at random; missing tests for known findings; command-line and startup errors |
| Build and CI | Workflows building twice or publishing mixed builds; permissions; signing; error reporting |

## How findings are tracked

Every finding keeps its number for good (new ones get the next number) and has these dates,
all in UTC:

- **Found:** when the finding was made, and at which commit.
- **Fixed:** when the fix went in. Tick the box (`- [x]`) at the same time.
- **Verified:** when the fix was checked and works (a passing CI run, a test, or a try-out on the
  platform it is about). Until then the status is "Fixed, not yet verified".
- **Re-checked:** for open findings, the last time a review saw the problem still in the code.

Status is one of **Open**, **Fixed in part** and **Fixed, not yet verified**.

**A verified finding moves to `FIXED.md`.** As soon as a fix is verified, delete the finding's row
from the Work list and its section from `review/`, and add a row to its category's table in
`FIXED.md`: number, priority, title, Fixed and Verified dates, and how it was verified (the test's
name, the CI run or the try-out). Update the counts at the top of both files and the category
counts, and say in the commit message which numbers moved and how each was verified. Only a
verified fix moves: a fix not yet verified, or only fixed in part, stays here until it is.
Reading the code or the diff is not verifying it. The full write-up stays in git history, and the
number is never used again. A finding that comes back is added here under a new number that names
the old one.

## Full review of `src/`: order and progress

`src/` (about 69,800 lines in 80 files) is read in full, one part at a time, in this order. The
order is by how much harm a bug can do: the audio engine first (dropouts, freezes, lost notes),
then everything that takes input from outside (the network, files from anywhere), and the
interface last (its bugs mostly look wrong rather than lose work).

Each part is done as the instructions above say: every line read as it is on `main`, findings
written into this file, and the part's row below filled in. To review a part again, use the same
files and the checklist for its area.

| Part | Area | Files | Lines | Done | Findings |
|---|---|---|---|---|---|
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500 |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505) |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513) |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519 |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538 |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537 |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549 |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560 |

The full read of `src/` was finished on 2026-12-03 at 13:47 UTC, at commit `98281ca`: 80 new
findings (#17–96), and every earlier open finding re-checked and still present.

The first pass reported at most 10 findings per part, and parts 3–7 reached that limit, so they
were read again in full with `--max-findings all` on 2026-12-03 at 14:25 UTC, at commit `bfb3e93`:
79 more findings (#113–191), with #36, #67, #82 and #90 found to reach further. Parts 1 and 2
returned fewer than 10, but were read again with no limit as well, since the instructions now
ask for it, on 2026-12-04 at commit `3c2e5d3`: part 2 at 05:02 UTC, 11 more findings (#192–202),
and part 1 at 05:05 UTC, 15 more (#203–217). Part 8 was read with no limit from the start.

The fixes for 36 findings (commit `686a37a`, merged in pull request #7) were reviewed on
2026-12-04 at 06:00 UTC, at commit `f42c86a`: 14 new findings (#218–231), five of them gaps in
those fixes, so #1, #36, #38, #58 and #204 are marked "Fixed in part".

A third round, parts 3 to 8, ran on 2026-12-04 from 06:23 to 06:42 UTC at commit `53c9200`
(parts 1 and 2 had their no-limit pass that morning): 84 new findings, #232–315. Its first read of
part 6a went by risk, so 6a was read again in full.

The fixes for 16 findings from the third round (commit `7cc2736`, on `main`) were reviewed on
2026-12-04 at 11:50 UTC with `--max-findings all`: 14 new findings (#316–329), two of them gaps in
those fixes, so #65 and #225 are marked "Fixed in part".

The fixes in commit `56a9cb3` (on `main`) were reviewed on 2026-12-04 at 12:39 UTC with
`--max-findings all`: 12 new findings (#330–341). Five fixes did not work or brought a problem back, so
#223, #261, #318, #319, #321, #326 and #327 are marked "Fixed in part".

From here on, reviews are targeted, not full passes. On 2026-12-04 at 14:34 UTC, at commit `9fdf8f8`,
`engine.rs` (by risk: device sync, clip following, the loop, panic guards, the render pass, reopening
the output) and `als.rs` (in full, without its tests) were reviewed with `--max-findings all`: 9 new
findings (#343–351); #227 and #225 are marked "Fixed in part"; #205, #240, #330, #332, #333 and
#338 still present; #221's fix checked and in place (`src/engine.rs:2699`).

The fixes in commit `d4ce62c` (on `main`) were reviewed on 2026-12-04 at 18:59 UTC with
`--max-findings all` (`src/` only; most of the change is clippy rewriting): 8 new findings (#352–359);
#330, #333, #335, #345 and #349 are marked "Fixed in part"; the totals were recounted and #204
brought in line with #220.

On 2026-12-05 at 12:33 UTC, at commit `db0b913`, the code that takes outside input (`mcp.rs`, `mcp_live.rs`,
`netsync.rs`, `midi_in.rs`, `plugins.rs`) was reviewed in full with `--max-findings all`: 10 new
findings (#360–369); #2, #6–8, #27, #29, #31, #33 and #192–196 still present.

On 2026-12-05 at 12:55 UTC, at commit `db0b913`, the file loaders (`library.rs`, `sf2.rs`, `sfz.rs`,
`multisamp.rs`, `drumsamp.rs`, `midifile.rs`, `convert.rs`, `stems.rs`) were reviewed in full with
`--max-findings all`: 10 new findings (#370–379); #41–43, #118, #120, #121, #231–239, #241 and #242
still present.

On 2026-12-05 at 13:01 UTC, at commit `db0b913`, the song model and editing code (`selkeep.rs`, `actions.rs`,
`editops.rs` in full, `model.rs` by risk) was reviewed with `--max-findings all`: 9 new findings
(#380–388); #56 is marked "Fixed in part"; #59, #62, #63, #147, #153, #154, #265, #272, #275, #276
and #283 still present.

On 2026-12-05 at 13:13 UTC, at commit `db0b913`, instruments and effects (`inst.rs`, `inst/duo.rs`, `grain.rs`,
`fx.rs`–`fx5.rs`, `fx_sweep.rs`, `cycleblend.rs`, `convo.rs`) were reviewed in full with `--max-findings all`:
11 new findings (#389–399); the open findings among #44–53, #127–145 and #244–257 still present.

On 2026-12-05 at 13:19 UTC, at commit `db0b913`, the main interface views (`app.rs`, `arrange.rs`, `session.rs`,
`detail.rs`) were reviewed by risk with `--max-findings all`: 15 new findings (#400–414); the open
findings among #70, #72, #159–162, #187 and #284 still present.

On 2026-12-05 at 13:27 UTC, at commit `db0b913`, the interface panels and dialogs (`browser`, `clippanel`,
`controlbar`, `dialogs`, `devview`, `rackview`, `kitview`, `grainview`, `zoneview`, `menus`, `widgets`)
were reviewed in full with `--max-findings all`: 12 new findings (#415–426); the open findings among
#75, #77–79, #167, #168, #170, #174, #179, #289, #290 and #295–297 still present.

On 2026-12-05 at 14:19 UTC, at commit `db0b913`, part 8 (`.github/workflows/`, `build-linux.sh` and
the packaging and clean-up scripts in `tools/`) was reviewed in full with `--max-findings all`:
10 new findings (#427–436).

On 2026-12-05 at 14:21 UTC, at commit `db0b913`, the rest of part 2 (`command_run`, `commands`, `control`,
`surface`, `midi_out`, `mpe`) with `main.rs` and `build.rs` was reviewed in full with `--max-findings all`:
15 new findings (#437–451); the open findings among #30, #32, #87, #88, #92, #183, #185, #186, #188, #197,
#201, #229, #281, #300 and #301 still present.

On 2026-12-05 at 14:26 UTC, at commit `db0b913`, part 7's test and benchmark files (`golden`, `stress`,
`codec_tests`, `bench`) were reviewed in full with `--max-findings all`: 5 new findings (#452–456); the
open findings among #91, #93, #95, #180, #182, #184, #189, #190, #298, #299 and #302–304 still present.
With this, every part of the order has had a targeted review on 2026-12-05 (part 7's engine tests excepted).

On 2026-12-06 at 00:48 UTC the code changes of fix rounds 90-100 (`07a31e6..2ad3cf7`) were reviewed
with `--max-findings all`: 11 new findings (#457-467); #354 and #125 are only fixed in part (see #457
and #458); #88 still present. #145, #155, #243, #359, #399, #449 and #450 were put back as fixed and not
yet verified: they had been removed after a reading of the diff, which is not a test, CI run or try-out.

On 2026-12-06 at 01:08 UTC a second, high-effort pass over the fix rounds' changes to `engine.rs`,
`model.rs`, `app.rs` and `netsync.rs` found 11 more findings (#468-478); #205 is fixed only in part (see
#470), #468 brings back #27, and #457, #460, #462, #463, #466 and #467 are still present.

On 2026-12-06 25 fixes were verified by tests that fail when the fix is taken out, and removed: #3, #35,
#37, #58, #73, #114, #115, #117, #122, #123, #124, #150, #152, #159, #204, #228, #240, #270, #288, #297,
#330, #332, #336, #355 and #442 (the tests are named in the commit that removed them).
Then 7 more: #2, #221, #344, #350, #353 and #357 by tests that fail without their fix, and #244 by a test
showing the reverb stays free of NaN (the filters' own guard also catches it).
Then #217 and #366, by export tests that fail without their fix.

Each part is one careful read, not a proof: findings come from reading the code, not running it,
until a test shows them.

## Work list

Every finding, by category and then priority. Work from the top of a category, or pick all the
**High** ones first; open the finding's section in its category's file (listed at the end) for where it is and how
to fix it. When a
fix goes in, fill in **Fixed** here and in its section, and tick its box; once it is verified,
move the finding to `FIXED.md`. On 2026-12-09 the list holds 14 High, 95 Medium and 160 Low findings
and 2 Info: 89 open, 5 fixed in part and 177 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 18 | Audio engine | Medium | Long recordings reallocate the take on the audio thread | Fixed in part, see #487 | 2026-12-03 13:10 | 2026-12-08 15:10 |  |
| 20 | Audio engine | Medium | Many more allocations on the audio thread every block | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:10 |  |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 205 | Audio engine | Medium | Reopening the output at another sample rate drops MIDI out, chase and plug-in state | Fixed, not yet verified | 2026-12-04 05:05 | 2026-12-06 02:27 |  |
| 207 | Audio engine | Medium | Deleting or reordering a rack chain rebuilds the later chains' devices under the audio lock | Fixed, not yet verified | 2026-12-04 05:05 | 2026-12-08 15:20 |  |
| 208 | Audio engine | Medium | Export, freeze and bounce are cut short or padded when the Set has a tempo lane | Fixed, not yet verified | 2026-12-04 05:05 | 2026-12-08 13:49 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 484 | Audio engine | Medium | Recorded and monitored input can be seconds old after the engine stops reading for a while (#21's fix) | Open | 2026-12-09 06:57 | | |
| 485 | Audio engine | Medium | An External Audio Effect on a return track or Main passes its sound through dry | Open | 2026-12-09 06:57 | | |
| 486 | Audio engine | Medium | A modulator on Main aimed at Main's own volume or pan does nothing | Open | 2026-12-09 06:57 | | |
| 487 | Audio engine | Medium | Recording still asks for memory on the audio thread when the window draws slowly (#18 again) | Open | 2026-12-09 06:57 | | |
| 19 | Audio engine | Low | The worker threads are started on the audio thread | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 01:24 |  |
| 23 | Audio engine | Low | Launching a scene with a tempo clones the whole Set under the lock | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 01:24 |  |
| 24 | Audio engine | Low | A Hi-Quality effect on a wider bus allocates on the audio thread | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 01:24 |  |
| 25 | Audio engine | Low | The FFT quietly takes a lock, or skips the transform, on bad input | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 01:24 |  |
| 338 | Audio engine | Low | Syncing the engine searches the old track list once per track, under the lock | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 488 | Audio engine | Low | `keep_pool` can start and then tear down a second worker pool for nothing | Open | 2026-12-09 06:57 | | |
| 364 | Security and network | Medium | `map_modulator` maps to the wrong control on a plug-in with more than 256 parameters | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 16:46 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 368 | Security and network | Low | Network Sync shows as on with no error when its thread cannot start | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 16:46 |  |
| 446 | Security and network | Low | `app.command` answers 'unknown command' for commands that exist but can't run here | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 16:46 |  |
| 8 | Security and network | Info | Anyone on the network can change tempo and start/stop | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-08 16:38 |  |
| 29 | Security and network | Medium | A stream of UDP packets stops Network Sync from sending | Fixed, not yet verified | 2026-12-03 13:18 | 2026-12-05 16:46 |  |
| 192 | Security and network | Medium | A copy joining Network Sync can switch the session to its own tempo | Fixed, not yet verified | 2026-12-04 05:02 | 2026-12-07 15:42 |  |
| 195 | Security and network | Medium | In live mode, an assistant's `save_set` saves hosted plug-ins at their last-saved patch | Fixed, not yet verified | 2026-12-04 05:02 | 2026-12-05 16:46 |  |
| 196 | Security and network | Medium | An assistant's `export_audio` starts hosted plug-ins off the UI thread, with stale state | Fixed, not yet verified | 2026-12-04 05:02 | 2026-12-05 16:46 |  |
| 493 | Security and network | Medium | At the 'Play & navigate' level an assistant can edit the Set through `view.take_lanes` | Open | 2026-12-09 07:05 | | |
| 494 | Security and network | Medium | At the 'Play & navigate' level an assistant can change the person's saved settings through View zoom | Open | 2026-12-09 07:05 | | |
| 495 | Security and network | Medium | `set_clip_notes` takes any clip length and any note start or length | Open | 2026-12-09 07:05 | | |
| 126 | Security and network | Low | On Windows, another user can take over AbleCraft's hand-over pipe | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 16:38 |  |
| 496 | Security and network | Low | `run_command` reports success for commands that did nothing | Open | 2026-12-09 07:05 | | |
| 497 | Security and network | Low | `wait_for_change` ends on an assistant's own edits, not only the person's | Open | 2026-12-09 07:05 | | |
| 498 | Security and network | Low | The MCP server refuses a valid token when the client writes 'bearer' in another case | Open | 2026-12-09 07:05 | | |
| 500 | Security and network | Low | Requests queued when the MCP server restarts get a 504 timeout instead of a clear refusal | Open | 2026-12-09 07:05 | | |
| 30 | MIDI | Medium | Sending MIDI out can stall the audio thread, and its queue has no limit | Fixed, not yet verified | 2026-12-03 13:18 | 2026-12-08 01:24 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 438 | MIDI | Medium | Quitting or turning the audio engine off leaves notes sounding on an external synth | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 16:05 |  |
| 492 | MIDI | Medium | All Notes Off from a keyboard leaves channel 1's notes and earlier notes on a channel held, and cuts other channels' notes | Open | 2026-12-09 07:05 | | |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Open | 2026-12-09 07:05 | | |
| 363 | Interface | Medium | The first plug-in folder change of a session rescans the old folders | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 21:13 |  |
| 415 | Interface | Medium | View > Zoom In makes the interface smaller on a display scaled above 100 % | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 66 | Interface | Medium | The note editor copies the whole Set every frame when folded to the scale | Fixed, not yet verified | 2026-12-03 13:38 | 2026-12-07 15:42 |  |
| 67 | Interface | Medium | A very long note or clip freezes the editors | Fixed, not yet verified | 2026-12-03 13:38 | 2026-12-04 07:33 |  |
| 76 | Interface | Low | Show Similar Files freezes the window while it analyses every sample | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-05 21:59 |  |
| 77 | Interface | Low | The Groove chooser reads every groove file every frame while open | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-07 15:42 |  |
| 80 | Interface | Low | A very short fader jumps to +6 dB when pressed | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-07 17:16 |  |
| 82 | Interface | Low | The interface takes the engine lock every frame to read the sample rate | Fixed, not yet verified | 2026-12-03 13:43 | 2026-12-07 16:11 |  |
| 156 | Interface | High | Dragging the loop brace's start handle can crash AbleCraft | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 05:42 |  |
| 259 | Interface | High | Dragging a clip envelope's last point can crash AbleCraft | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 07:33 |  |
| 260 | Interface | High | Dragging an automation point crashes on a Set with points out of order or NaN | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 07:33 |  |
| 277 | Interface | High | Delete or Cut from an arrangement clip's menu crashes AbleCraft | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 278 | Interface | High | Deleting or ungrouping a track from Session View's name plate crashes AbleCraft | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 279 | Interface | High | Deleting a scene from its menu crashes AbleCraft when a row below is visible | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 280 | Interface | High | Deleting a locator or time signature change from its menu crashes AbleCraft | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 529 | Interface | High | Drawing the waveform of audio with no frames crashes AbleCraft | Open | 2026-12-09 07:44 | | |
| 161 | Interface | Medium | Moving an arrangement clip sweeps up automation it passes over | Fixed in part, see #540 | 2026-12-03 14:25 | 2026-12-07 17:16 |  |
| 162 | Interface | Medium | A clip dropped or pasted onto a group or frozen track disappears | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 17:28 |  |
| 167 | Interface | Medium | Settings > Audio lists the system's inputs every frame | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 16:11 |  |
| 168 | Interface | Medium | The browser does work that grows with the square of the list, every frame | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 13:49 |  |
| 261 | Interface | Medium | Edit > Delete from the menu deletes the whole clip while notes are selected | Fixed, not yet verified | 2026-12-04 06:27 | 2026-12-04 15:43 |  |
| 281 | Interface | Medium | MIDI clock, mapped knobs and control surfaces flood the undo history | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-05 18:47 |  |
| 283 | Interface | Medium | Clicking the beat ruler while playing skips note chasing | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-05 16:05 |  |
| 318 | Interface | Medium | Edit > Delete deletes leftover selected notes instead of the track or clip just picked | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 15:43 |  |
| 331 | Interface | Medium | Edit > Delete with notes selected deletes the whole clip again | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 165 | Interface | Low | Automation points snap to the grid with Snap off | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 17:16 |  |
| 174 | Interface | Low | The Drum Synth's pads can leave a note held | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 16:05 |  |
| 175 | Interface | Low | Cycle Blend's view caches analyses by memory address | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 17:22 |  |
| 176 | Interface | Low | Loading Cycle Blend's source B also fills an empty A | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 16:33 |  |
| 177 | Interface | Low | A theme test races the other theme tests | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 178 | Interface | Low | The status bar's clip overview copies the whole clip every frame | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 15:42 |  |
| 198 | Interface | Low | The Plug-Ins browser reads and parses the plug-in list from disk every frame | Fixed, not yet verified | 2026-12-04 05:02 | 2026-12-07 15:42 |  |
| 289 | Interface | Low | Settings > Plug-Ins reads the plug-in list from disk every frame | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 15:42 |  |
| 290 | Interface | Low | With Settings open, the interface takes the engine lock several times a frame | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 16:11 |  |
| 294 | Interface | Low | The test tone's audio is freed on the audio thread | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 01:46 |  |
| 295 | Interface | Low | Dragging the time signature denominator from 32 or 64 jumps elsewhere | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 16:33 |  |
| 327 | Interface | Low | `Song::fix` now checks every note and lane on every frame with a pending edit | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-04 15:43 |  |
| 406 | Interface | Low | A clip drag moves whichever clip now sits at the dragged clip's old index | Fixed, not yet verified | 2026-12-05 13:19 | 2026-12-06 15:28 |  |
| 410 | Interface | Low | A Ctrl+drag on notes that ends where it started leaves a duplicate on top of each note | Fixed, not yet verified | 2026-12-05 13:19 | 2026-12-07 17:16 |  |
| 414 | Interface | Low | With tap-to-start on and a 1/x time signature, the first tap starts playback at the old tempo | Fixed, not yet verified | 2026-12-05 13:19 | 2026-12-07 17:16 |  |
| 421 | Interface | Low | The Clip panel's Start, End, Position and Length can show an impossible sixteenth | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 16:33 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 425 | Interface | Low | The drum pad panel's Volume knob jumps a quiet pad up and can store a macro's value | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 426 | Interface | Low | The metronome popup's Volume goes to 200 %, Settings' slider only to 150 % | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 16:33 |  |
| 443 | Interface | Low | A quick drag on an MPE point can add a new point instead of moving it | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-07 17:16 |  |
| 448 | Interface | Low | The MPE tab builds a curve for every note with expression each frame, visible or not | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-07 16:11 |  |
| 423 | Interface | Low | Dragging a rack from the browser into a chain nests a rack inside a rack | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-06 13:44 |  |
| 171 | Interface | Medium | Stretch ×2 or /2 leaves the loop and markers behind | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 01:41 |  |
| 197 | Interface | Low | The MPE tab freezes the window on a Set with a time signature of 0 | Fixed, not yet verified | 2026-12-04 05:02 | 2026-12-05 15:30 |  |
| 420 | Interface | Low | Options > Edit Key Map opens Settings every time, even when turning Key Map off | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 18:47 |  |
| 170 | Interface | Medium | Rack macro mappings move to the wrong chain or device | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 01:41 |  |
| 526 | Interface | Medium | Dragging a Multi Sampler zone's End to 0 s makes it play the whole sample | Open | 2026-12-09 07:44 | | |
| 538 | Interface | Medium | Recording, Duplicate, Copy to Arrangement and copy-drags can leave two clips playing over each other on one lane (#405 again) | Open | 2026-12-09 07:46 | | |
| 540 | Interface | Medium | A clip dragged onto another track and then sideways moves the wrong automation (#161's fix doesn't cover it) | Open | 2026-12-09 07:46 | | |
| 541 | Interface | Medium | A device's Move Left and Move Right can put an effect before the instrument, and add empty undo steps | Open | 2026-12-09 07:46 | | |
| 543 | Interface | Medium | Takes recorded at once on two tracks whose names clean up alike are written to one file, one over the other | Open | 2026-12-09 07:46 | | |
| 544 | Interface | Medium | Notes recorded into a playing session clip land in the wrong place when its start marker or loop start isn't 0 | Open | 2026-12-09 07:46 | | |
| 499 | Interface | Low | An MPE point drag can move a point on another note when the picked note changes mid-drag | Open | 2026-12-09 07:05 | | |
| 509 | Interface | Low | A second, different file dialog asked for in the same frame is silently dropped | Open | 2026-12-09 07:16 | | |
| 527 | Interface | Low | A zone's Start and End fields can cross, leaving a zone that plays one frame | Open | 2026-12-09 07:44 | | |
| 528 | Interface | Low | The Tuner names octaves one higher than the rest of AbleCraft | Open | 2026-12-09 07:44 | | |
| 530 | Interface | Low | Removing a drum pad's effect indexes the edited kit with positions found in the old one | Open | 2026-12-09 07:44 | | |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Open | 2026-12-09 07:44 | | |
| 532 | Interface | Low | The Generate picker marks no entry when a clip stores an index past the end | Open | 2026-12-09 07:44 | | |
| 533 | Interface | Low | After slicing or deleting a zone, the zone count under the editor is out of date for a frame | Open | 2026-12-09 07:44 | | |
| 534 | Interface | Low | The browser's Back and Forward keep Show Similar Files and the old folder lists | Open | 2026-12-09 07:44 | | |
| 535 | Interface | Low | A saved thread count above this computer's cores shows no choice in Settings but stays in use | Open | 2026-12-09 07:44 | | |
| 536 | Interface | Low | Settings re-applies the performance settings every frame it is shown | Open | 2026-12-09 07:44 | | |
| 537 | Interface | Low | The craft theme's JSON is rebuilt before every frame | Open | 2026-12-09 07:44 | | |
| 539 | Interface | Low | After New or Open, tracks can show the old Set's lane heights and automation lanes | Open | 2026-12-09 07:46 | | |
| 542 | Interface | Low | After inserting, duplicating or deleting a scene, the scenes below show a stray number beside their row number | Open | 2026-12-09 07:46 | | |
| 545 | Interface | Low | Insert Track with a group selected puts the new track between the group's header and its members | Open | 2026-12-09 07:46 | | |
| 546 | Interface | Low | Deleting an arrangement clip leaves the multi-clip selection naming other clips | Open | 2026-12-09 07:46 | | |
| 547 | Interface | Low | After Narrow or Widen Grid, the status line names the wrong grid | Open | 2026-12-09 07:46 | | |
| 548 | Interface | Low | With the computer MIDI keyboard on a non-QWERTY layout, some key mappings never fire and some note keys stop playing | Open | 2026-12-09 07:46 | | |
| 86 | Tests and startup | High | If the DirectX/Vulkan/Metal renderer can't start, AbleCraft never opens again | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-04 05:42 |  |
| 83 | Tests and startup | Medium | The "sounds the same with threads" tests can pass without testing anything | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 89 | Tests and startup | Medium | The device golden test checks nothing for 19 of its runs | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 90 | Tests and startup | Medium | The worst findings (#1, #17, #34, #55) have no test | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-08 16:11 |  |
| 439 | Tests and startup | Medium | The command-line modes can hang on exit after loading a hosted plug-in | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 21:13 |  |
| 84 | Tests and startup | Low | `new_devices_are_made_outside_the_lock` fails at random | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 85 | Tests and startup | Low | The Network Sync test depends on timing | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 482 | Tests and startup | Low | With an unknown ABLECRAFT_GRAPHICS value, a DirectX start that fails no longer puts the setting back | Fixed, not yet verified | 2026-12-07 01:31 | 2026-12-07 23:05 |  |
| 91 | Tests and startup | Low | Any value of ABLECRAFT_WRITE_GOLDEN rewrites the golden data | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 93 | Tests and startup | Low | The codec and export tests only check the left channel | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 94 | Tests and startup | Low | A test opens the machine's real audio devices | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 96 | Tests and startup | Low | A missing icon file builds the Windows exe without its icon, silently | Fixed, not yet verified | 2026-12-03 13:47 | 2026-12-07 23:05 |  |
| 180 | Tests and startup | Medium | The sound comparisons in tests miss NaN | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 181 | Tests and startup | Medium | 68 device golden runs are just the input passed through | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 182 | Tests and startup | Medium | The device golden test skips devices missing from the recording | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 298 | Tests and startup | Medium | The edit fuzz never plays most of the Sets it makes | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 16:11 |  |
| 483 | Tests and startup | Medium | The two new FFT misuse tests fail in CI, which tests the release build | Open | 2026-12-09 06:57 | | |
| 550 | Tests and startup | Medium | The edit fuzz can't see a device that crashes during its renders | Open | 2026-12-09 07:52 | | |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 184 | Tests and startup | Low | The edit fuzz copies #56's bug and cannot see that kind of damage | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 16:11 |  |
| 189 | Tests and startup | Low | The benchmark report says "best of three" but runs five | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 190 | Tests and startup | Low | The codec tests leave their files in the temp folder | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 191 | Tests and startup | Low | A test helper returns a constant that looks like a measurement | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-07 23:05 |  |
| 229 | Tests and startup | Low | Any window error switches the Graphics setting back to OpenGL | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-06 18:24 |  |
| 299 | Tests and startup | Low | The stress report's "Wait now" column times a sync with nothing to do | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 23:05 |  |
| 302 | Tests and startup | Low | The stacked stress Set is not mixed as its comment says | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 23:05 |  |
| 303 | Tests and startup | Low | `--profile` lists the External Instrument stand-in as a real device | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 23:05 |  |
| 304 | Tests and startup | Low | Re-recording the demo Set golden file fails without `tests/golden/` | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-07 23:05 |  |
| 340 | Tests and startup | Low | The edit fuzz still uses `fix()` where the app now uses `sanitize()` | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 398 | Tests and startup | Low | The every-control test silently skips any device whose two renders differ | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-07 23:05 |  |
| 447 | Tests and startup | Low | The command tests pass for ids that have no handler | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-07 23:05 |  |
| 452 | Tests and startup | Low | The capacity test and benchmark start mid-song without chasing the notes already sounding | Fixed, not yet verified | 2026-12-05 14:26 | 2026-12-06 13:32 |  |
| 454 | Tests and startup | Low | The giant-Set report says it reopened whole after comparing only the track count | Fixed, not yet verified | 2026-12-05 14:26 | 2026-12-06 13:32 |  |
| 549 | Tests and startup | Low | `--stress` exits 0 when the giant Set doesn't reopen whole (#186 again) | Open | 2026-12-09 07:52 | | |
| 551 | Tests and startup | Low | The panic tests can fail at random on the shared panic counter | Open | 2026-12-09 07:52 | | |
| 552 | Tests and startup | Low | `--mcp` exits 0 when the MCP server stops on an error | Open | 2026-12-09 07:52 | | |
| 553 | Tests and startup | Low | The rule that puts the Graphics setting back to OpenGL has no test, though it has broken three times | Open | 2026-12-09 07:52 | | |
| 554 | Tests and startup | Low | `play_test_no_note_hangs` passes in its Latch and Echo cases even if no note ever sounds | Open | 2026-12-09 07:52 | | |
| 555 | Tests and startup | Low | Command-line options that don't apply to the chosen mode are ignored without a word | Open | 2026-12-09 07:52 | | |
| 556 | Tests and startup | Low | The error for two modes at once names only 7 of the 12 modes | Open | 2026-12-09 07:52 | | |
| 262 | Files | High | Locate Missing Samples still reaches network computers a Set names | Fixed, not yet verified | 2026-12-04 06:30 | 2026-12-04 07:33 |  |
| 118 | Files | Medium | Convert to MIDI puts notes at the wrong times on looped or warped clips | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 14:07 |  |
| 121 | Files | Low | A SoundFont sample below 8 kHz plays too high and too fast | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 01:46 |  |
| 479 | Files | Low | Every sample file below 8 kHz is still read as 8 kHz, so it plays too high and too fast (#121 again) | Fixed, not yet verified | 2026-12-07 01:31 | 2026-12-08 01:46 |  |
| 326 | Files | Low | The count of samples on another computer can be wrong | Fixed, not yet verified | 2026-12-04 11:50 | 2026-12-08 02:33 |  |
| 231 | Files | Low | The SFZ cap of 1,024 settings per header lets about 2,047 through | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-07 01:41 |  |
| 236 | Files | Medium | Convert to New MIDI Track can put two instruments on one track | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-07 01:41 |  |
| 501 | Files | Medium | Separate Stems can still run out of memory on a recording that passes the 10-minute check (#43 again) | Open | 2026-12-09 07:16 | | |
| 503 | Files | Medium | SFZ release-trigger regions, round-robins and random layers all play at once on every note | Open | 2026-12-09 07:16 | | |
| 504 | Files | Medium | Convert Melody to MIDI hangs and fills memory on audio below 100 Hz sample rate | Open | 2026-12-09 07:16 | | |
| 505 | Files | Medium | Sets handed to the running AbleCraft can be lost while the new launch says they were handed over (#458 again) | Open | 2026-12-09 07:16 | | |
| 507 | Files | Medium | Opening a huge `.sfz` reads the whole file into memory, twice, with no size limit | Open | 2026-12-09 07:16 | | |
| 408 | Files | Low | Opening a huge `.ablecraft` file can use up all memory | Fixed, not yet verified | 2026-12-05 13:19 | 2026-12-07 01:41 |  |
| 502 | Files | Low | An empty or damaged `instance.key` breaks single-instance for good | Open | 2026-12-09 07:16 | | |
| 506 | Files | Low | A launch whose hand-over write fails takes the single-instance socket from the copy still running | Open | 2026-12-09 07:16 | | |
| 508 | Files | Low | Two SoundFonts of one name can share a sample folder when their 32-bit hashes collide | Open | 2026-12-09 07:16 | | |
| 45 | Instruments and effects | Medium | Grain Studio allocates hundreds of strings on the audio thread every block | Fixed, not yet verified | 2026-12-03 13:28 | 2026-12-08 00:13 |  |
| 49 | Instruments and effects | Medium | Loading a sample into Cycle Blend stalls the audio | Fixed, not yet verified | 2026-12-03 13:28 | 2026-12-08 14:07 |  |
| 390 | Instruments and effects | Medium | The Convolution Reverb with a long Decay is likely to overload the audio thread at high sample rates | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 16:38 |  |
| 391 | Instruments and effects | Medium | A drum kit with many macro mappings does quadratic work on every engine sync | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 00:13 |  |
| 394 | Instruments and effects | Medium | The granular instruments look up controls by name inside per-sample and per-grain loops | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 00:13 |  |
| 140 | Instruments and effects | Low | Grain Stream and Studio can allocate on the audio thread while a key is held | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-08 00:13 |  |
| 253 | Instruments and effects | Low | The spectral effects move their whole input window every sample | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-08 00:13 |  |
| 389 | Instruments and effects | Low | If the Convolution Reverb's builder thread dies, the reverb stops updating and frees partitions on the audio thread | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 00:13 |  |
| 397 | Instruments and effects | Low | A burst of notes on a Plucked Duo Synth can overload one audio block | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 00:13 |  |
| 244 | Instruments and effects | Medium | One NaN sample in an impulse response makes the Convolution Reverb output NaN for good | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-05 15:30 |  |
| 511 | Instruments and effects | Medium | Grain Studio plays out of tune in a non-equal tuning, by several semitones with Glide up (#138 again) | Open | 2026-12-09 07:29 | | |
| 512 | Instruments and effects | Medium | Duo Synth: with the pedal down, a key struck again is cut off at pedal-up (#131 again) | Open | 2026-12-09 07:29 | | |
| 510 | Instruments and effects | Low | A Multi Sampler voice can keep playing a replaced sample at the old position and pitch | Open | 2026-12-09 07:16 | | |
| 513 | Instruments and effects | Low | The six drum synths ignore All Sound Off and All Notes Off (#396 again) | Open | 2026-12-09 07:29 | | |
| 514 | Instruments and effects | Low | Cycle Blend and the granular instruments start notes queued before a Stop, which then hang | Open | 2026-12-09 07:29 | | |
| 515 | Instruments and effects | Low | A stolen granular voice's grains keep playing at the old pitch with the new note's envelope | Open | 2026-12-09 07:29 | | |
| 516 | Instruments and effects | Low | Stutter Repeat with Grid 1 Bar cuts its slice short below about 28 BPM | Open | 2026-12-09 07:29 | | |
| 517 | Instruments and effects | Low | The Saturating Limiter reports less latency than it adds when 3 ms isn't a whole number of samples | Open | 2026-12-09 07:29 | | |
| 60 | Song model and editing | Medium | The tempo follower does heavy work on the audio thread once a second | Fixed, not yet verified | 2026-12-03 13:32 | 2026-12-08 01:46 |  |
| 153 | Song model and editing | Medium | Consolidated audio drifts out of time when the tempo changes | Fixed in part, see #518 | 2026-12-03 14:25 | 2026-12-08 02:33 |  |
| 266 | Song model and editing | Medium | Audio Quantize throws away hand-placed warp markers | Fixed, not yet verified | 2026-12-04 06:30 | 2026-12-08 02:33 |  |
| 272 | Song model and editing | Low | Slice to New MIDI Track slices audio the clip never plays | Fixed, not yet verified | 2026-12-04 06:30 | 2026-12-08 02:33 |  |
| 155 | Song model and editing | Low | The Showcase's Info text gets the Fill's follow action backwards | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 148 | Song model and editing | Medium | Save as Default Set drops hosted plug-ins' settings | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-04 07:33 |  |
| 265 | Song model and editing | Medium | Slice to New MIDI Track can make a track with two instruments | Fixed, not yet verified | 2026-12-04 06:30 | 2026-12-07 01:41 |  |
| 518 | Song model and editing | Medium | Consolidate gives out-of-time audio in a Set with a tempo lane (#153's fix doesn't reach it) | Open | 2026-12-09 07:40 | | |
| 519 | Song model and editing | Medium | Consolidating MIDI puts clip envelope points where the clip was never heard (#154 again) | Open | 2026-12-09 07:40 | | |
| 520 | Song model and editing | Medium | Insert, Delete, Cut, Paste and Duplicate Time on a frozen track are undone by Unfreeze | Open | 2026-12-09 07:40 | | |
| 521 | Song model and editing | Low | Audio Quantize turns warping on and sets the clip's tempo even when it pins no hits | Open | 2026-12-09 07:40 | | |
| 522 | Song model and editing | Low | Separate Stems on a deactivated clip makes silent, deactivated stems | Open | 2026-12-09 07:40 | | |
| 523 | Song model and editing | Low | Slice to New MIDI Track's '1 Bar' uses the Set's base time signature | Open | 2026-12-09 07:40 | | |
| 524 | Song model and editing | Low | Slice to New MIDI Track doesn't keep the source clip's loop | Open | 2026-12-09 07:40 | | |
| 525 | Song model and editing | Low | The Tempo Follower can jump on one fresh estimate after a silence | Open | 2026-12-09 07:40 | | |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 13 | Build and release | Medium | A release mixes builds from different commits | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 11 | Build and release | Medium | A second macOS workflow builds every push twice | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 98 | Build and release | High | A commit whose tests fail is still published as the Latest release | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 97 | Build and release | Medium | Running Build by hand on any branch publishes that branch as the Latest release | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 100 | Build and release | Medium | The Linux release is packed by an unpinned, unchecked download | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 19:53 |  |
| 306 | Build and release | Medium | The Linux AppImage needs glibc 2.38 or newer | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 19:03 |  |
| 342 | Build and release | Medium | Installing a newer version gives no update prompt, and the install location is not remembered | Fixed in part, see #559 | 2026-12-04 12:58 | 2026-12-09 06:10 |  |
| 427 | Build and release | Medium | The Windows release may not start on a PC without the Visual C++ runtime | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 19:03 |  |
| 428 | Build and release | Medium | On macOS, double-clicking a .ablecraft or .als file does not open it | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 20:03 |  |
| 557 | Build and release | Medium | The Linux menu entry doesn't start AbleCraft when the install folder's path has a space, and a pipe or ampersand in it can stop the install | Open | 2026-12-09 08:07 | | |
| 558 | Build and release | Medium | The Windows installer won't build for a pre-release version | Open | 2026-12-09 08:07 | | |
| 559 | Build and release | Medium | Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it) | Open | 2026-12-09 08:07 | | |
| 561 | Build and release | Medium | A release can go out without the Windows installer its notes promise | Open | 2026-12-09 08:07 | | |
| 105 | Build and release | Low | One Build run can cancel another branch's, and Build has no token limits | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 107 | Build and release | Low | The release job and the packaging scripts read the version differently | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 312 | Build and release | Low | The AppImage script assumes x86_64 | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 18:13 |  |
| 314 | Build and release | Low | The advice for opening the unsigned macOS app no longer works | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 18:13 |  |
| 432 | Build and release | Low | The macOS release fails at random when hdiutil reports "Resource busy" | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:13 |  |
| 433 | Build and release | Low | On Linux, .ablecraft files are not associated with AbleCraft | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 19:03 |  |
| 435 | Build and release | Low | A pre-release version gives the macOS app an invalid bundle version | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:13 |  |
| 451 | Build and release | Low | Windows GNU builds get no icon, with no warning | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-06 13:32 |  |
| 562 | Build and release | Low | Moving a Linux install with `--dir` leaves the old program behind when either version is unknown | Open | 2026-12-09 08:07 | | |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Open | 2026-12-09 08:07 | | |
| 566 | Build and release | Low | The Linux install writes an icon cache that can hide icons other apps add later | Open | 2026-12-09 08:07 | | |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Open | 2026-12-09 08:07 | | |
| 429 | CI | Medium | Build scripts of vendored crates can read a token that can write issues | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 14 | CI | Low | The review report points to a full list that does not exist | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 99 | CI | Medium | A branch name with a quote can overwrite or close another branch's fix list | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 101 | CI | Medium | If clippy cannot run, the fix list says "0 findings" | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 309 | CI | Medium | Third-party actions are pinned to movable tags | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 19:53 |  |
| 106 | CI | Low | Two quick pushes to a new branch can make two fix-list issues | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 108 | CI | Low | A cut-off report keeps empty lint headings | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 109 | CI | Low | The fix-list issue never says whether the tests passed | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:18 |  |
| 308 | CI | Low | The review workflow can miss its fix-list issue and open a duplicate | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 431 | CI | Low | Builds and the clippy report change with every new Rust release | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 19:53 |  |
| 434 | CI | Low | Deleting a tag can cancel the review run of a branch with the same name | Fixed in part, see #565 | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 564 | CI | Low | Once the review report is cut, the full report gets a heading above every item | Open | 2026-12-09 08:07 | | |
| 565 | CI | Low | Deleting a branch can cancel another branch's review run (#434's fix covers only tags) | Open | 2026-12-09 08:07 | | |
| 560 | Tools and check scripts | Medium | mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again) | Open | 2026-12-09 08:07 | | |
| 111 | Tools and check scripts | Low | `remove-unused-files.ps1`: the soundcraft-dsp part is stale and its module test can misfire | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-06 21:36 |  |
| 112 | Tools and check scripts | Low | The packaging and check scripts leave temporary folders behind | Fixed, not yet verified | 2026-12-03 14:03 | 2026-12-08 18:13 |  |
| 310 | Tools and check scripts | Low | capture-popups' startup wait can crash or not wait at all | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-06 21:36 |  |
| 313 | Tools and check scripts | Low | linux-feature-check finds nothing when run outside the repository root | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-06 21:36 |  |
| 315 | Tools and check scripts | Low | capture-popups passes any extra word in a wheel step as a key flag | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-06 21:36 |  |
| 436 | Tools and check scripts | Low | remove-unused-files.ps1 cuts the first letter off every path when the repository is at a drive root | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-06 21:36 |  |
| 568 | Tools and check scripts | Low | single-instance-check.py can end with a traceback instead of FAIL | Open | 2026-12-09 08:07 | | |
| 329 | Code quality | Info | The fix commits reached `main` without a pull request | Open | 2026-12-04 11:50 | | |
| 481 | Code quality | Low | `stems::separate`'s doc comment sits on `MAX_SECS` | Fixed, not yet verified | 2026-12-07 01:31 | 2026-12-07 15:42 |  |
| 145 | Code quality | Low | The `TUNE` table is written but never read | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 20:24 |  |
| 243 | Code quality | Low | A settings doc comment sits on the wrong field | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-05 20:24 |  |
| 339 | Code quality | Low | `remap_track`'s doc comment starts with another function's text | Fixed, not yet verified | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 351 | Code quality | Low | `run_effect`'s doc comment sits on `fault` | Fixed, not yet verified | 2026-12-04 14:34 | 2026-12-04 15:43 |  |
| 359 | Code quality | Low | `run_devices`' doc comment starts with a stray line about rack chains | Fixed, not yet verified | 2026-12-04 18:59 | 2026-12-05 20:24 |  |
| 399 | Code quality | Low | Four doc comments sit on the wrong item | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-05 20:24 |  |
| 449 | Code quality | Low | Three doc comments about the command catalog are out of date | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 20:24 |  |
| 450 | Code quality | Low | The plug-in shutdown comment in `main.rs` sits above the graphics fallback | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 20:24 |  |
| 467 | Code quality | Low | Four more doc comments sit on the wrong item | Fixed, not yet verified | 2026-12-06 00:48 | 2026-12-07 01:41 |  |
| 489 | Code quality | Low | `keep_take_room` carries `keep_pool`'s doc comment | Open | 2026-12-09 06:57 | | |
| 490 | Code quality | Low | `Fft::process`'s doc says a short buffer is left as it is, but it is now zeroed | Open | 2026-12-09 06:57 | | |
| 10 | Dependencies | Low | `url` 2.5.8 has a known hole; one crate is yanked | Fixed, not yet verified | 2026-12-03 02:51 | 2026-12-04 21:10 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (17)
- [Security and network](review/security-and-network.md) (17)
- [MIDI](review/midi.md) (7)
- [Interface](review/interface.md) (75)
- [Files](review/files.md) (16)
- [Instruments and effects](review/instruments-and-effects.md) (18)
- [Song model and editing](review/song-model-and-editing.md) (15)
- [Tests and startup](review/tests-and-startup.md) (40)
- [Build and release](review/build-and-release.md) (29)
- [CI](review/ci.md) (15)
- [Tools and check scripts](review/tools-and-check-scripts.md) (8)
- [Code quality](review/code-quality.md) (13)
- [Dependencies](review/dependencies.md) (1)
