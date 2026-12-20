# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(118).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 616 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 103 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 8 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 7 | Nothing to verify yet |
| Numbered findings | 734 | 616 fully verified (84 %) |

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
8. **Commit `ISSUES(N).md`, `FIXED.md` and `review/` on a branch and open a pull request**; never push straight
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

**Whoever fixes a finding never validates it** (the person, 2026-12-18): the builder making a fix
sets **Fixed**, ticks the box and names the test that should prove it in a "To verify" line, and
leaves the finding here. Only a separate review, or the person, checks that proof and moves it.
On 2026-12-18 #67, #168, #448, #593 and #638-#640, which the builder had fixed and moved itself,
were put back here for that check.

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707 |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710 |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716 |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720 |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730 |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part) |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present |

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

On 2026-12-20 from 10:29 to 11:10 UTC, at commit `156ab2cb`, every part was reviewed again at medium effort,
one part at a time, with `--max-findings all`: 33 new findings (#701-716, #718-734), and the person reported #717
(drum kits silent after an update). A separate validation then checked the fixes not yet verified: 14 moved to
`FIXED.md` (#439, #641-645, #648-651, #654, #660, #687, #690), each by a test seen failing with its fix taken out in a
worktree at `156ab2cb` (or, for #439, a try-out with the Raum VST3); #647 is fixed only in part (its fix brought #720);
#652's fixed half is proven by its test. The rest need hardware, a Mac, Linux, a GitHub event or can only be read.

Each part is one careful read, not a proof: findings come from reading the code, not running it,
until a test shows them.

## Work list

Every finding, by category and then priority. Work from the top of a category, or pick all the
**High** ones first; open the finding's section in its category's file (listed at the end) for where it is and how
to fix it. When a
fix goes in, fill in **Fixed** here and in its section, and tick its box; once it is verified,
move the finding to `FIXED.md`. On 2026-12-20 the list holds 6 High, 70 Medium and 41 Low findings
and 1 Info: 82 open, 8 fixed in part and 28 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

The fixes no test can show (they need hardware, a Mac, the installer, a GitHub event or the person's
go-ahead) have a try-out each in [`docs/TRY-OUTS.md`](docs/TRY-OUTS.md); keep it in step too.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 701 | Audio engine | Medium | An Audio Effect Rack with no chains silences its track | Fixed, not yet verified | 2026-12-20 10:29 | 2026-12-20 11:44 |  |
| 702 | Audio engine | Medium | After Stop, or switching Latch off, while a key is down, Latch never lets go of its notes again | Fixed, not yet verified | 2026-12-20 10:29 | 2026-12-20 11:49 |  |
| 703 | Audio engine | Medium | Pitch in 'drop' range mode throws away note-offs, so a note hangs when the range or transpose changes while it is held | Fixed, not yet verified | 2026-12-20 10:29 | 2026-12-20 11:52 |  |
| 704 | Audio engine | Medium | MIDI Echo and Strum time a copy's note-off from the setting at release, so it can come before its note-on and the note hangs | Fixed, not yet verified | 2026-12-20 10:29 | 2026-12-20 11:57 |  |
| 705 | Audio engine | Medium | A plug-in inside a rack chain or a drum-kit return opens no editor and its devices get no meter or scope | Fixed, not yet verified | 2026-12-20 10:29 | 2026-12-20 12:02 |  |
| 706 | Audio engine | Medium | A Delay Compensation change during playback asks for and frees memory on the audio thread (#571, #586, #593 again) | Open (held back: came back after a fix) | 2026-12-20 10:29 |  |  |
| 707 | Audio engine | Medium | A track whose Audio To goes to another (non-group) track exports a silent stem | Fixed, not yet verified | 2026-12-20 10:29 | 2026-12-20 12:11 |  |
| 338 | Audio engine | Low | Syncing the engine searches the old track list once per track, under the lock | Fixed in part, see #699 | 2026-12-04 12:39 | 2026-12-04 15:43 |  |
| 699 | Audio engine | Low | Syncing the engine still compares every track with every other when it drops removed tracks (#338's fix doesn't cover it) | Fixed, not yet verified | 2026-12-17 22:58 | 2026-12-20 17:18 |  |
| 646 | Audio engine | Low | A quick key tap can hang a note when 64 or more live events wait in one callback | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:22 |  |
| 652 | Security and network | High | With no saved plug-in list, the first listing loads every plug-in binary on the interface thread, and a hanging plug-in hangs every launch | Fixed in part (the scan runs off the window thread; a hanging plug-in still stops the list) | 2026-12-17 21:50 | 2026-12-18 08:26 |  |
| 708 | Security and network | Medium | During the first plug-in scan the window still freezes when it needs a plug-in, as the scan holds the hosts' registry lock (#652's fix doesn't cover it) | Fixed, not yet verified | 2026-12-20 10:37 | 2026-12-20 12:18 |  |
| 709 | Security and network | Medium | An assistant can add clips and notes on a frozen track (#362's fix covers only devices) | Fixed, not yet verified | 2026-12-20 10:37 | 2026-12-20 12:28 |  |
| 710 | Security and network | Medium | run_command file.save reports success to assistants and scripts when the save failed | Fixed, not yet verified | 2026-12-20 10:37 | 2026-12-20 12:33 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 647 | MIDI | Medium | Control-surface and pad-grid lights wait on a full MIDI-out queue while holding the engine lock (#30's fix doesn't cover them) | Fixed in part, see #720 | 2026-12-17 21:50 | 2026-12-18 09:40 |  |
| 720 | MIDI | Medium | After the MIDI-out queue fills once, pad-grid and surface lights keep it full for good and crowd out note output (#647's fix brought it) | Open (held back: came back after a fix) | 2026-12-20 10:58 |  |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 669 | Interface | Medium | A sample or clip dropped on a frozen or group track goes in, and is lost at Unfreeze (#282's fix doesn't cover clips) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 12:37 |  |
| 670 | Interface | Medium | Delete or Cut from an Arrangement clip's right-click menu also removes the Ctrl-picked clips | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 12:41 |  |
| 671 | Interface | Medium | Group to Drum Kit is offered for a Convolution Reverb and puts an instrument among audio effects | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 12:45 |  |
| 672 | Interface | Medium | The Arm buttons work on frozen tracks, and what is recorded is lost at Unfreeze (#616's fix doesn't cover the buttons) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 12:51 |  |
| 673 | Interface | Medium | A drop into the empty space for a new track puts the new track inside the last group | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 12:57 |  |
| 674 | Interface | Medium | Pasting a copied track can land between a group's header and its members, still in its old group (#545's fix doesn't cover paste) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:02 |  |
| 675 | Interface | Medium | Stop All Clips, a mapped Stop All and an empty grid pad keep a session slot recording | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:07 |  |
| 676 | Interface | Medium | Two held notes of the same pitch on different channels or ports record as one | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:11 |  |
| 677 | Interface | Medium | A note held when MIDI Map mode is switched on keeps sounding | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:16 |  |
| 678 | Interface | Medium | Capture MIDI mixes two clocks, so a note held across Play or Stop gets a wrong length | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:20 |  |
| 680 | Interface | Medium | Collect All and Save takes two different samples with the same name and size as one | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:24 |  |
| 683 | Interface | Medium | Favorites lists only items that are also in 'All', and matches them by name alone | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:31 |  |
| 685 | Interface | Medium | Middle-button panning barely works while the Console or Second Window is open | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 13:36 |  |
| 694 | Interface | Medium | The Arrangement automation chooser and MIDI mapping reach the wrong control on a plug-in with more than 256 controls (#364's fix doesn't cover them) | Fixed, not yet verified | 2026-12-17 23:00 | 2026-12-20 13:41 |  |
| 695 | Interface | Medium | Show Similar Files still leaves out the second and later Places (#639's fix keeps only the own folder and the first Place) | Fixed, not yet verified | 2026-12-17 23:00 | 2026-12-20 13:46 |  |
| 168 | Interface | Medium | The browser does work that grows with the square of the list, every frame | Fixed in part, see #696 | 2026-12-03 14:25 | 2026-12-16 |  |
| 639 | Interface | Medium | Show Similar Files can leave out the samples in the Places, even the chosen sample's own folder (#76's fix) | Fixed in part, see #695 | 2026-12-16 19:31 | 2026-12-16 |  |
| 721 | Interface | Medium | Group to Drum Kit, replacing an instrument and hot-swap leave automation, clip envelopes and modulators aimed at the removed device | Fixed, not yet verified | 2026-12-20 10:58 | 2026-12-20 13:53 |  |
| 722 | Interface | Medium | A library MIDI clip dropped on a filled slot replaces its clip without a word, and ignores the row it was dropped on | Fixed, not yet verified | 2026-12-20 10:58 | 2026-12-20 13:58 |  |
| 723 | Interface | Medium | Dragging several picked Arrangement clips moves only the grabbed clip's automation | Fixed, not yet verified | 2026-12-20 10:58 | 2026-12-20 14:16 |  |
| 724 | Interface | Medium | Capture Scene copies a frozen track's clip into the new row,, and Unfreeze loses it | Fixed, not yet verified | 2026-12-20 10:58 | 2026-12-20 14:07 |  |
| 725 | Interface | Medium | The Groove Pool's '1/8T' Base sets a 1/16-triplet grid | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-20 14:02 |  |
| 726 | Interface | Medium | The rack view edits chains and devices by position, so a chain inserted or removed in the same pass edits the wrong device or panics (#530/#626 again, in racks) | Open (held back: came back after a fix) | 2026-12-20 11:02 |  |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-20 15:35 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 668 | Interface | Low | The take-lanes button in an Arrangement track header does nothing | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:33 |  |
| 679 | Interface | Low | The Clip View's envelope target carries over to a clip on another track | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:38 |  |
| 681 | Interface | Low | The Solo button in an Arrangement track header isn't exclusive like the mixer's | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:33 |  |
| 682 | Interface | Low | The mixer's exclusive Solo leaves return tracks soloed (#275 again) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:33 |  |
| 684 | Interface | Low | With file extensions hidden, Favorites cuts sample names that contain dots | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:45 |  |
| 686 | Interface | Low | A tag you added can't be removed after Show File Extensions is switched (#625's fix covers only showing it) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:45 |  |
| 696 | Interface | Low | The browser's sub-tag chips search every sub-tag for each main tag, every frame (#168's fix doesn't cover them) | Fixed, not yet verified | 2026-12-17 23:00 | 2026-12-20 17:49 |  |
| 698 | Interface | Low | A sound card input plugged in later shows in Settings only after Rescan, not when Settings is reopened (#167's fix) | Fixed, not yet verified | 2026-12-17 23:00 | 2026-12-20 17:54 |  |
| 728 | Interface | Low | A drum pad's FX chips and + button run under its Send A/B boxes, and clicks go to the wrong control | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-20 18:14 |  |
| 729 | Interface | Low | The kit's Chain List drops the pads that don't fit, with no scrolling | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-20 18:14 |  |
| 730 | Interface | Low | The control bar's position and loop fields can read one sixteenth early ('1.4.4' for '2.1.1') | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-20 18:01 |  |
| 609 | Files | Medium | The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written | Fixed, not yet verified | 2026-12-12 13:10 | 2026-12-13 01:30 |  |
| 653 | Files | Medium | Live Set arrangement clips with a start marker play from the wrong place (the marker is counted twice) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 15:39 |  |
| 711 | Files | Medium | Notes switched off in a Live Set are dropped when it opens, and lost for good at Save | Fixed, not yet verified | 2026-12-20 10:42 | 2026-12-20 15:49 |  |
| 712 | Files | Medium | Clip volume envelopes from a Live Set come in nearly flat | Fixed, not yet verified | 2026-12-20 10:42 | 2026-12-20 15:53 |  |
| 713 | Files | Medium | Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them | Fixed, not yet verified | 2026-12-20 10:42 | 2026-12-20 16:03 |  |
| 715 | Files | Medium | SFZ loop_mode=one_shot is ignored, so drum SFZ instruments are cut off at note-off | Fixed, not yet verified | 2026-12-20 10:42 | 2026-12-20 15:59 |  |
| 506 | Files | Low | A launch whose hand-over write fails takes the single-instance socket from the copy still running | Fixed, not yet verified | 2026-12-09 07:16 | 2026-12-09 14:20 |  |
| 716 | Files | Low | A drum rack with a drum rack inside a pad puts the wrong samples on the wrong pads | Fixed, not yet verified | 2026-12-20 10:42 | 2026-12-20 18:34 |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 394 | Instruments and effects | Medium | The granular instruments look up controls by name inside per-sample and per-grain loops | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 00:13 |  |
| 244 | Instruments and effects | Medium | One NaN sample in an impulse response makes the Convolution Reverb output NaN for good | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-05 15:30 |  |
| 655 | Instruments and effects | Medium | All Sound Off doesn't silence the granular instruments; their release keeps spawning grains (#251's fix doesn't go far enough) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:08 |  |
| 656 | Instruments and effects | Medium | Loading an impulse response into an existing Convolution Reverb rebuilds it under the engine lock, so the audio drops out | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:28 |  |
| 657 | Instruments and effects | Medium | The Convolution Reverb and Time Align go to sleep before their delayed sound comes out | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:21 |  |
| 714 | Instruments and effects | Medium | Stop doesn't silence a One-Shot Sampler hit still in its attack (#242's fix doesn't cover the attack) | Fixed, not yet verified | 2026-12-20 10:42 | 2026-12-20 16:13 |  |
| 253 | Instruments and effects | Low | The spectral effects move their whole input window every sample | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-08 00:13 |  |
| 658 | Instruments and effects | Low | A burst of note-ons can overload one String Physics block (#397 again, in another instrument) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 18:22 |  |
| 659 | Instruments and effects | Low | Stutter Repeat skips the boundary playback starts on, so its first repeat comes one Interval late | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 18:29 |  |
| 661 | Song model and editing | Medium | Consolidated audio gets the track's Track Delay twice | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:32 |  |
| 662 | Song model and editing | Medium | A copied track loses any modulator mapped to its own volume or pan | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:36 |  |
| 663 | Song model and editing | Medium | Duplicate Loop on a MIDI clip with Loop off and an End marker adds a half that never plays | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:40 |  |
| 664 | Song model and editing | Medium | Ungroup of a rack can put a MIDI effect after the instrument, where it does nothing (#404's fix doesn't check the order) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:44 |  |
| 665 | Song model and editing | Medium | Copy, Paste and Duplicate Time straighten bent automation | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:51 |  |
| 666 | Song model and editing | Medium | Consolidate drops every unlinked clip envelope (#154's fix covers only linked ones) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 16:55 |  |
| 718 | Song model and editing | Medium | Consolidated audio drifts out of time when the tempo changes inside the range | Fixed, not yet verified | 2026-12-20 10:54 | 2026-12-20 17:00 |  |
| 719 | Song model and editing | Medium | Copy and Duplicate Time start with the wrong value when an automation step sits at the range start | Fixed, not yet verified | 2026-12-20 10:54 | 2026-12-20 16:51 |  |
| 667 | Song model and editing | Low | Consolidating MIDI clips with different grooves loses the swing (#154's fix covers only matching grooves) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:23 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 697 | Tests and startup | Low | #168's timing test can pass with the slow tag search put back | Fixed, not yet verified | 2026-12-17 23:00 | 2026-12-20 18:53 |  |
| 731 | Tests and startup | Low | In a linked git worktree, new commits don't update the version the program shows | Fixed, not yet verified | 2026-12-20 11:06 | 2026-12-20 18:41 |  |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 342 | Build and release | Medium | Installing a newer version gives no update prompt, and the install location is not remembered | Fixed in part, see #559 | 2026-12-04 12:58 | 2026-12-09 06:10 |  |
| 428 | Build and release | Medium | On macOS, double-clicking a .ablecraft or .als file does not open it | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 20:03 |  |
| 700 | Build and release | Low | On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it) | Fixed, not yet verified | 2026-12-17 22:58 | 2026-12-20 19:17 |  |
| 558 | Build and release | Medium | The Windows installer won't build for a pre-release version | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 559 | Build and release | Medium | Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it) | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 689 | Build and release | Medium | A Linux update can delete the program it has just installed when two paths name the same folder | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:05 |  |
| 733 | Build and release | Medium | The macOS builds lack the JIT entitlements, so a plug-in that generates code at runtime fails or crashes | Fixed, not yet verified | 2026-12-20 11:10 | 2026-12-20 17:12 |  |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 732 | CI | High | The tests run only on Linux, so a release can go out broken on Windows or either Mac | Fixed, not yet verified | 2026-12-20 11:10 | 2026-12-20 13:32 |  |
| 634 | CI | Medium | Re-running an older main run can publish an older commit as the Latest release | Fixed, not yet verified | 2026-12-12 13:46 | 2026-12-13 01:30 |  |
| 691 | CI | Medium | The fix list reports '0 lint findings' when clippy failed only in vendored code (#101 again) | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:13 |  |
| 693 | CI | Medium | Re-running an older Build run on main cancels the newest commit's build, so that commit gets no release | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:13 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 308 | CI | Low | The review workflow can miss its fix-list issue and open a duplicate | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 434 | CI | Low | Deleting a tag can cancel the review run of a branch with the same name | Fixed in part, see #565 | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 565 | CI | Low | Deleting a branch can cancel another branch's review run (#434's fix covers only tags) | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 734 | CI | Low | A release can come out without the manual PDF its notes promise | Fixed, not yet verified | 2026-12-20 11:10 | 2026-12-20 19:07 |  |
| 560 | Tools and check scripts | Medium | mcp-check.py can hang for good, and reports PASS when `wait_for_change` never answers (#102 again) | Fixed in part, see #590 | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 329 | Code quality | Info | The fix commits reached `main` without a pull request | Open | 2026-12-04 11:50 | | |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (12)
- [Security and network](review/security-and-network.md) (5)
- [MIDI](review/midi.md) (6)
- [Interface](review/interface.md) (38)
- [Files](review/files.md) (8)
- [Instruments and effects](review/instruments-and-effects.md) (10)
- [Song model and editing](review/song-model-and-editing.md) (9)
- [Tests and startup](review/tests-and-startup.md) (4)
- [Build and release](review/build-and-release.md) (14)
- [CI](review/ci.md) (10)
- [Tools and check scripts](review/tools-and-check-scripts.md) (1)
- [Code quality](review/code-quality.md) (1)
