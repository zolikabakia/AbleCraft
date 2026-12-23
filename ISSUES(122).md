# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(122).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 781 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 97 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 4 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 21 | Nothing to verify yet |
| Numbered findings | 903 | 781 fully verified (86 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back)
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back)
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important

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
move the finding to `FIXED.md`. On 2026-12-20 the list holds 5 High, 48 Medium and 68 Low findings
and 1 Info: 21 open, 4 fixed in part and 97 fixed and not yet verified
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
| 822 | Audio engine | Medium | A recording longer than about 4 minutes still grows the take's chunk list on the audio thread (#18 again) | Fixed, not yet verified | 2026-12-22 13:25 | 2026-12-22 17:55 |  |
| 843 | Audio engine | Medium | Chord and Scale's record of held keys is never cleared, so the #824 fix wears out and can end the wrong notes (came in with #824's fix) | Open (held back: came in with #824's fix) | 2026-12-22 18:00 |  |  |
| 844 | Audio engine | Medium | Back to Arrangement (or deleting the playing clip) while playing leaves notes hanging on an external synth | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 20:11 |  |
| 803 | Security and network | Medium | A Network Sync packet from any internet address still changes the tempo and starts or stops the transport (#26 again; #766's fix covers only learn) | Fixed, not yet verified | 2026-12-22 10:10 | 2026-12-22 18:04 |  |
| 825 | Security and network | Medium | A second AbleCraft copy marks the plug-in another copy is scanning as hung and skips it until Rescan (came in with #652's scan marker) | Fixed, not yet verified | 2026-12-22 13:40 | 2026-12-22 18:13 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 842 | Security and network | Low | A LAN computer can make Network Sync send packets to any port on this computer's loopback | Fixed, not yet verified | 2026-12-22 17:20 | 2026-12-22 20:03 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 845 | MIDI | Medium | MIDI clock out sends Song Position only at start, so slaved hardware drifts after a loop wrap or a locate | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 20:29 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 857 | MIDI | Low | Queued pad-grid and surface lights can go out on the wrong MIDI port after the output list changes (came in with #827's fix) | Open (held back: came in with #827's fix) | 2026-12-22 18:00 |  |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed in part (EGL side: #837) | 2026-12-20 11:02 | 2026-12-21 21:49 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 813 | Interface | Medium | Moving a picked block of Session clips while one plays hands the play state along the block to the wrong clip (came in with #794's fix) | Fixed, not yet verified | 2026-12-22 11:00 | 2026-12-22 18:30 |  |
| 814 | Interface | Medium | An old Shift block of Session slots comes back when its last slot is clicked again, and Delete removes the whole old block (came in with #795's fix) | Fixed, not yet verified | 2026-12-22 11:00 | 2026-12-22 18:36 |  |
| 815 | Interface | Medium | Session block moves and deletes change clips on frozen tracks, which the Arrangement refuses (#620's rule; came in with #794/#795's fix) | Fixed, not yet verified | 2026-12-22 11:00 | 2026-12-22 18:54 |  |
| 816 | Interface | Medium | Delete in the Arrangement deletes a Session block that is no longer shown (came in with #795's fix) | Fixed, not yet verified | 2026-12-22 11:00 | 2026-12-22 19:01 |  |
| 817 | Interface | Medium | A time selection over a folded group shows its members' clips selected, but Delete and moves leave them and still swallow the key (came in with #797/#798's fix) | Fixed, not yet verified | 2026-12-22 11:00 | 2026-12-22 19:11 |  |
| 838 | Interface | Medium | Capture MIDI and Session Record put a clip into a frozen MIDI track, lost at Unfreeze (#669/#672 again) | Fixed, not yet verified | 2026-12-22 14:30 | 2026-12-22 18:54 |  |
| 841 | Interface | Medium | An assistant's set_clip_notes with bars on a non-looping clip with an End marker still stops at the old marker (#740 again) | Open (held back: #740 again) | 2026-12-22 17:20 |  |  |
| 856 | Interface | Medium | Mapped Play, clock Stop, Network Sync stop and toggle_play still stop on a stale 'playing' and send the playhead home (#804/#805 again) | Open (held back: #804/#805 again) | 2026-12-22 18:00 |  |  |
| 858 | Interface | Medium | Moving the Arrangement time selection moves the clips but leaves their track automation behind | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:09 |  |
| 860 | Interface | Medium | The rack's chain list can edit the wrong chain or crash after an earlier edit in the same pass (#726 again: its fix covers device tabs) | Open (held back: #726 again) | 2026-12-22 18:00 |  |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 826 | Interface | Low | wait_for_change wakes on an assistant's own launches, transport moves and selections (#497 again) | Fixed, not yet verified | 2026-12-22 13:40 | 2026-12-22 18:20 |  |
| 855 | Interface | Low | Moving or copying the Arrangement time selection leaves the destination lanes out of start order | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:09 |  |
| 861 | Interface | Low | Favorited tunings and template tracks never appear under Favorites, and a template track shares its key with a library clip (#683 again) | Open (held back: #683 again) | 2026-12-22 18:00 |  |  |
| 862 | Interface | Low | The clip panel's Loop Length can show an impossible value such as 0. 3. 4 | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:17 |  |
| 863 | Interface | Low | Dragging the Pitch box can move a note twice when the selection holds it twice | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:17 |  |
| 864 | Interface | Low | The browser's tag filter keeps rows that only share a name with a matching row | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:22 |  |
| 866 | Interface | Low | The status bar's clip overview puts its playhead in the wrong place for a clip whose loop doesn't start at 0 | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:32 |  |
| 609 | Files | Medium | The shared mimeinfo.cache and the other Linux registration files are rewritten in place, so a crash can leave them half-written | Fixed, not yet verified | 2026-12-12 13:10 | 2026-12-13 01:30 |  |
| 713 | Files | Medium | Export Portable Set leaves plug-ins on return tracks, Main and group tracks unfrozen, though it promises a Set that plays without them | Fixed in part (plug-ins named; rendering them needs the person's choice, see its section) | 2026-12-20 10:42 | 2026-12-20 16:03 |  |
| 853 | Files | Medium | Slicing, Separate Stems or Consolidate after an Undo can overwrite sample files a saved Set still uses | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 21:51 |  |
| 865 | Files | Medium | Export Portable Set says no track uses a plug-in when the plug-in tracks failed to freeze | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:26 |  |
| 506 | Files | Low | A launch whose hand-over write fails takes the single-instance socket from the copy still running | Fixed, not yet verified | 2026-12-09 07:16 | 2026-12-09 14:20 |  |
| 772 | Files | Low | On Windows another account can still take over the hand-over pipe after AbleCraft exits: the pipe's secret name can be listed and never changes (#126 again) | Fixed in part, not yet verified (held back) | 2026-12-21 04:05 | 2026-12-21 22:20 |  |
| 846 | Files | Low | Two AbleCraft launches at the same moment both open a window, and on Linux/macOS the first loses its hand-over socket | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 21:10 |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 394 | Instruments and effects | Medium | The granular instruments look up controls by name inside per-sample and per-grain loops | Fixed, not yet verified | 2026-12-05 13:13 | 2026-12-08 00:13 |  |
| 244 | Instruments and effects | Medium | One NaN sample in an impulse response makes the Convolution Reverb output NaN for good | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-05 15:30 |  |
| 807 | Instruments and effects | Medium | A held Multi Sampler note jumps to another slice when zones sharing one sample are deleted or reordered (#510 again: the sample-address check doesn't catch it) | Fixed, not yet verified | 2026-12-22 10:25 | 2026-12-22 19:18 |  |
| 808 | Instruments and effects | Medium | The Drum Sampler Kit can panic on the audio thread when a pad's right channel is shorter than its left | Open | 2026-12-22 10:35 |  |  |
| 832 | Instruments and effects | Medium | The Saturating Limiter hard-clips a slightly smaller peak arriving within the lookahead after a bigger one (#128 again) | Fixed, not yet verified | 2026-12-22 14:05 | 2026-12-22 19:26 |  |
| 847 | Instruments and effects | Medium | A warped Multi Sampler zone that loops ignores its loop start and loops the whole part | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 21:15 |  |
| 848 | Instruments and effects | Medium | Stacks writes the wrong chords: its ladder starts at Lowest, not the key's root | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 21:20 |  |
| 849 | Instruments and effects | Medium | Granular: later notes of a chord can go silent once the shared grain pool is full | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 21:24 |  |
| 253 | Instruments and effects | Low | The spectral effects move their whole input window every sample | Fixed, not yet verified | 2026-12-04 06:23 | 2026-12-08 00:13 |  |
| 810 | Song model and editing | Medium | Slice to New MIDI Track puts the default MIDI track's effects, level and routing on the slices (#779's case, for slices) | Open (waits for the person) | 2026-12-22 10:45 |  |  |
| 834 | Song model and editing | Medium | Consolidating the end of a long looping MIDI clip can give an empty clip (#750 again: its fix covers only split pieces) | Fixed, not yet verified | 2026-12-22 14:15 | 2026-12-22 19:34 |  |
| 835 | Song model and editing | Medium | After Consolidate, a part from a clip with no envelope stops following the track's automation (came in with the #154/#613/#666 fixes) | Fixed, not yet verified | 2026-12-22 14:15 | 2026-12-22 19:34 |  |
| 850 | Song model and editing | Medium | Paste Time and Duplicate Time change automation outside the range when the lane has no point after the paste point (#811 again: its fix covers new lanes) | Open (held back: #811 again) | 2026-12-22 18:00 |  |  |
| 851 | Song model and editing | Medium | Import MIDI File puts a multi-part file's tracks in reverse order and selects the wrong one | Open | 2026-12-22 18:00 |  |  |
| 852 | Song model and editing | Medium | Insert MIDI Clip's frozen-track check can look at another track than the one that gets the clip (#780 again) | Open (held back: #780 again) | 2026-12-22 18:00 |  |  |
| 854 | Song model and editing | Medium | sanitize leaves out clip fades, offset, gain, transpose and detune, and never checks a frozen track's kept original | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:00 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed, not yet verified | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 840 | Tests and startup | Low | A block quote that crosses a page break in the PDF manual gets a bar down most of the page, or none | Fixed, not yet verified | 2026-12-22 14:40 | 2026-12-22 22:43 |  |
| 867 | Tests and startup | Low | The random-edit fuzz builds Sets the app can never make (instruments on audio and group tracks) | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:37 |  |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 342 | Build and release | Medium | Installing a newer version gives no update prompt, and the install location is not remembered | Fixed, not yet verified | 2026-12-04 12:58 | 2026-12-09 06:10 |  |
| 428 | Build and release | Medium | On macOS, double-clicking a .ablecraft or .als file does not open it | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 20:03 |  |
| 700 | Build and release | Low | On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it) | Fixed, not yet verified | 2026-12-17 22:58 | 2026-12-20 19:17 |  |
| 558 | Build and release | Medium | The Windows installer won't build for a pre-release version | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 559 | Build and release | Medium | Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it) | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 689 | Build and release | Medium | A Linux update can delete the program it has just installed when two paths name the same folder | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:05 |  |
| 839 | Build and release | Medium | On Windows the command-line modes (--export, --stress, --bench, --docs, --version) return at once and lose their exit code (came in with #800's fix) | Fixed, not yet verified | 2026-12-22 14:40 | 2026-12-22 18:25 |  |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 732 | CI | High | The tests run only on Linux, so a release can go out broken on Windows or either Mac | Fixed, not yet verified | 2026-12-20 11:10 | 2026-12-20 13:32 |  |
| 634 | CI | Medium | Re-running an older main run can publish an older commit as the Latest release | Fixed, not yet verified | 2026-12-12 13:46 | 2026-12-13 01:30 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 308 | CI | Low | The review workflow can miss its fix-list issue and open a duplicate | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 859 | Code quality | Low | Doc comments sit above the wrong functions | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:46 |  |
| 868 | Code quality | Low | grid_feedback and surface_feedback keep a check that can't fail and repeat the same outputs block (came with #827) | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:48 |  |
| 869 | Code quality | Low | run_block_id is a 25-line copy of run_block | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:50 |  |
| 870 | Code quality | Low | Four copies of the channel/frame-count helper under three names | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:53 |  |
| 871 | Code quality | Low | gain_or_off, coef, to_db and bq are copied between the fx files | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:55 |  |
| 872 | Code quality | Low | Granular repeats its 'no playable sample' early-return block | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 22:57 |  |
| 873 | Code quality | Low | Tests hand-roll temp folders instead of test_dir::TestDir | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:01 |  |
| 874 | Code quality | Low | Five Consolidate tests repeat the same warped-audio setup | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:04 |  |
| 875 | Code quality | Low | Hand-written xorshift loops off the audio thread duplicate dsp_common::Rng | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:07 |  |
| 876 | Code quality | Low | Effect test helpers copied between test modules | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:13 |  |
| 877 | Code quality | Low | Instruments' basics! macro re-types plugin_basics | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:16 |  |
| 878 | Code quality | Low | echo_times only forwards to Echo::times_ms | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:19 |  |
| 879 | Code quality | Low | arr_clip_notes and arr_point_times work out the same loop geometry | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:21 |  |
| 880 | Code quality | Low | key_press_value is a test-only forwarder | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:24 |  |
| 881 | Code quality | Low | Two MCP tools repeat Track::replace_range by hand | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:27 |  |
| 882 | Code quality | Low | Delay Compensation key is unpacked into pdc_compute three times | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:32 |  |
| 883 | Code quality | Low | keyed_sidechain and run_keyed copy the same key-lag body; a doc paragraph is on the wrong fn | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:34 |  |
| 884 | Code quality | Low | split_pan_mix is used only by its test; the real mixer has its own copy | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:39 |  |
| 885 | Code quality | Low | launch_scene and launch_row repeat the per-track queueing loop | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:42 |  |
| 886 | Code quality | Low | Live gain to dB conversion written out four times | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:47 |  |
| 887 | Code quality | Low | Unused functions: Rt::track_rt, Rt::any_session_override, library::load_scala | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:51 |  |
| 888 | Code quality | Low | 'Let go of a switched-off MIDI device' dispatch written three times | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:54 |  |
| 889 | Code quality | Low | request_new/request_open/request_quit only forward one call | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-22 23:57 |  |
| 890 | Code quality | Low | MIDI in and out list their ports with the same code | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:00 |  |
| 891 | Code quality | Low | Ordering::Relaxed spelled out in full about 35 times in engine.rs | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:03 |  |
| 892 | Code quality | Low | 'track then not_frozen' pair repeated in six MCP tools | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:06 |  |
| 893 | Code quality | Low | Crate-wide allow(dead_code) hides 12 functions nothing calls | Fixed in part | 2026-12-22 18:00 | 2026-12-23 00:09 |  |
| 894 | Code quality | Low | Two hand-written 20-field Clip literals repeat Clip::midi | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:13 |  |
| 895 | Code quality | Low | The same drag-to-change, double-click-to-reset field logic is written 10 times | Open | 2026-12-22 18:00 |  |  |
| 896 | Code quality | Low | Drag pixels to whole steps with a stored remainder is written 4 times | Open | 2026-12-22 18:00 |  |  |
| 897 | Code quality | Low | The chooser chevron is drawn by the same polyline in 5 places | Open | 2026-12-22 18:00 |  |  |
| 898 | Code quality | Low | Putting a dropped clip in the arrangement or a slot is written twice | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:22 |  |
| 899 | Code quality | Low | Transform and Generate run a note tool with the same 8 lines | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:19 |  |
| 900 | Code quality | Low | craftui has a private copy of theme::lerp | Fixed, not yet verified | 2026-12-22 18:00 | 2026-12-23 00:16 |  |
| 901 | Code quality | Low | Workflow repeats the build-error step 3 times and the apt list twice, with dead matrix.arch terms | Open | 2026-12-22 18:00 |  |  |
| 902 | Code quality | Low | Two MCP check scripts repeat the same start-AbleCraft code | Open | 2026-12-22 18:00 |  |  |
| 903 | Code quality | Low | Forwarding-only wrappers and local aliases in widgets.rs | Open | 2026-12-22 18:00 |  |  |
| 329 | Code quality | Info | The fix commits reached `main` without a pull request | Open | 2026-12-04 11:50 | | |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (5)
- [Security and network](review/security-and-network.md) (4)
- [MIDI](review/midi.md) (6)
- [Interface](review/interface.md) (22)
- [Files](review/files.md) (7)
- [Instruments and effects](review/instruments-and-effects.md) (10)
- [Song model and editing](review/song-model-and-editing.md) (7)
- [Tests and startup](review/tests-and-startup.md) (4)
- [Build and release](review/build-and-release.md) (14)
- [CI](review/ci.md) (5)
- [Tools and check scripts](review/tools-and-check-scripts.md) (0)
- [Code quality](review/code-quality.md) (38)
