# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(190).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 1014 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 186 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 1 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 3 | Nothing to verify yet |
| Numbered findings | 1204 | 1014 fully verified (84 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #908-910. Cycle 8 medium review 2026-12-23, `0b39e885`: #967-970. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1046-1072. |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #911-912. Cycle 8 medium review 2026-12-23, `0b39e885`: #971-972. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1073-1086. |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847 Cycle 7 medium review 2026-12-23, `7bd598e7`: #913-914; #932-933 held back (#829, #847 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #973-975; #932 still present. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1087-1102. |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849 Cycle 7 medium review 2026-12-23, `7bd598e7`: #915-919. Cycle 8 medium review 2026-12-23, `0b39e885`: #976. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1103-1121. |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #920 held back (#811 again), #921-922; #850 still present. Cycle 8 medium review 2026-12-23, `0b39e885`: #981 held back (#665 again); #851's cause found (note in its section). Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1122-1138. |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality Cycle 7 medium review 2026-12-23, `7bd598e7`: #923-926; #934-937 held back (#855, #618/#538, #669, #815 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #977-979; #982 held back (#541 again); #937 still present. Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1139-1166. |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #927-929. Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1167-1180. |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #938 held back (#867 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #980; #938 still present. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1181-1183. |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important Cycle 7 medium review 2026-12-23, `7bd598e7`: #930-931; #939 held back (#100 again). Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:36 UTC, `0d6b2dbd`: #1184-1194. |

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
move the finding to `FIXED.md`. On 2026-12-30 the list holds 14 High, 103 Medium and 73 Low findings
and 0 Info: 3 open, 1 fixed in part and 186 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

The fixes no test can show (they need hardware, a Mac, the installer, a GitHub event or the person's
go-ahead) have a try-out each in [`docs/TRY-OUTS.md`](docs/TRY-OUTS.md); keep it in step too.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1046 | Audio engine | High | Freeze loses a hosted plug-in's unsaved patch, and renders don't use it | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1067 | Audio engine | High | Pressing Stop can crash AbleCraft after an instrument has failed | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 1047 | Audio engine | Medium | An exported fade-out jumps back to full level for the tail | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1048 | Audio engine | Medium | Freezing, bouncing or consolidating a track assigned to crossfader A or B makes it 3 dB quieter | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1049 | Audio engine | Medium | Freezing a track with automated sends bakes the return effects into the audio, and they are heard twice afterwards | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1050 | Audio engine | Medium | Freezing or bouncing a looping Session clip whose loop start isn't 0 gives audio that loops at the wrong place | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1051 | Audio engine | Medium | A frozen Session clip with a start marker skips its beginning | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1052 | Audio engine | Medium | Sound card input never comes back after its device is unplugged | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1053 | Audio engine | Medium | The audio output isn't reopened when its stream becomes invalid | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1054 | Audio engine | Medium | Launching a scene doesn't cancel a clip that is only waiting to start | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1055 | Audio engine | Medium | Stop All Clips leaves clips that start anyway | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1056 | Audio engine | Medium | A track's own Back to Arrangement button is undone by the next Play if it is pressed while stopped | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1058 | Audio engine | Medium | An Envelope MIDI modulator never releases again after Stop is pressed while a note sounds | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1059 | Audio engine | Medium | Hardware following MIDI clock starts early during a count-in | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1061 | Audio engine | Medium | Plug-ins and bar-synced effects get the wrong bar after a time signature change | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1062 | Audio engine | Medium | Long notes end at the wrong time when the tempo changes while they sound | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1064 | Audio engine | Medium | An export ignores where the crossfader stands | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1068 | Audio engine | Medium | Playing a clip with note expression asks for memory on the audio thread every block | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1069 | Audio engine | Medium | A modulator cancels the automation of the control it is mapped to, and two modulators on one control don't add up | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1057 | Audio engine | Low | A sidechained effect can keep the wrong key delay after devices are moved on its track | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1060 | Audio engine | Low | Hardware following MIDI clock runs up to a sixteenth behind when playback starts or jumps between sixteenths | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1063 | Audio engine | Low | Exporting a loop range puts synced LFOs in the wrong phase | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1065 | Audio engine | Low | A note can hang when a MIDI effect rack's key zone is edited while the note is held | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1066 | Audio engine | Low | CC Control, MPE Control and MIDI Monitor do nothing inside a rack | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1070 | Audio engine | Low | A new instrument never gets CC Control's settings | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1071 | Audio engine | Low | A cued track inside a group is heard too early on a separate cue output when the group has devices with latency | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1072 | Audio engine | Low | Switching a track off with its Track Activator doesn't silence a hardware synth it plays | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:14 |  |
| 1073 | Security and network | High | A script can crash AbleCraft with a native stack overflow, losing unsaved work | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1074 | Security and network | High | A small script can make AbleCraft use up all the computer's memory, despite the 64 MB script limit | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1167 | Security and network | High | The Allow window can show one script and run another | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1075 | Security and network | Medium | A trial run of a script can change the person's state, although it needs only the Read only level and is never asked about | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1076 | Security and network | Medium | A script call with a misspelt or missing setting is accepted, and `set_clip_notes` then erases the clip's notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1077 | Security and network | Medium | An unknown `mode` silently does the more destructive thing | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1078 | Security and network | Medium | A script can freeze the window for up to 10 seconds, and Stop can't be clicked | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 1079 | Security and network | Medium | Switching Network Sync back on while playing can stop playback | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1080 | Security and network | Medium | On Linux, the assistant setup copied from Settings > MCP stops working when AbleCraft runs from its AppImage | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 1082 | Security and network | Low | `wait_for_change` can miss the person pressing Play or Stop | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1083 | Security and network | Low | `set_info` gives a wrong song length for a Set with tempo automation | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:04 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 1081 | MIDI | Medium | A Mackie Control's Rec button can arm a frozen track or a group, which the on-screen buttons and the Arm shortcut don't allow (#616 and #672 don't cover it) | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 1139 | Interface | High | A script that is still running when another Set is opened replaces that new Set with the old one when it ends | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1140 | Interface | High | Freezing an armed track leaves it armed, with no Arm button shown to switch it off, and what it then records is lost | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:30 |  |
| 1141 | Interface | High | Inserting, deleting or otherwise moving scene rows while an audio track records into a Session slot puts the take in the wrong slot, and it can replace another clip | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:14 |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-24 02:51 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 1084 | Interface | Medium | During Rescan, a loaded VST3 plug-in from a Set made on another system still reads as missing and its controls stop working (#912's fix doesn't cover it) | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1085 | Interface | Medium | Keyboard shortcuts used in a plug-in's window also play notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1142 | Interface | Medium | Cutting several picked Arrangement clips with Ctrl+X removes them all but keeps only one to paste | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1143 | Interface | Medium | Double-clicking a warp marker does not remove it, although its hint says it does | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1144 | Interface | Medium | Letting go of Alt before the mouse button while bending a clip envelope makes an unrelated point jump to the pointer | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1146 | Interface | Medium | With several Arrangement clips picked, a click outside the notes, or on the open clip's own note, can switch the editor to another clip | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1147 | Interface | Medium | Moving several notes with the arrow keys flattens a chord or phrase at the edge of the range, and moving back does not restore it | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1148 | Interface | Medium | Delete can remove a locator picked earlier instead of the track or device picked since | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1149 | Interface | Medium | A sample dropped in the empty band under the Arrangement's tracks makes a new track, but its clip goes into a Session slot instead of onto the timeline | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1150 | Interface | Medium | A note being heard from the note editor can sound without end when the editor goes away | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1151 | Interface | Medium | Capture MIDI loses the notes that are still held when it is pressed | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1152 | Interface | Medium | Pasted notes ignore the insert mark set in the note editor | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1153 | Interface | Medium | A clip pasted into the Arrangement can land away from the insert marker | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1154 | Interface | Medium | Pasting a clip in the Session View with a track title picked puts it into the Arrangement, out of sight | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1155 | Interface | Medium | The Copy, Cut and Duplicate shortcuts shown in the device and track menus do not work on a picked device or track title | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1156 | Interface | Medium | Bounce to New Track gives a clip at the wrong speed when the Set's tempo changes over time | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1157 | Interface | Medium | Copy to Arrangement gives a clip that does not loop the wrong length when it has an End marker | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1160 | Interface | Medium | A script that ends while the person is holding a drag replaces the Set under that drag | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1161 | Interface | Medium | In a script, a command run after a tool edit can act on a different clip or track from the one selected | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1162 | Interface | Medium | Paste Bounced Audio of a trimmed or split Arrangement clip pastes the whole source clip | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1164 | Interface | Medium | With several tracks picked, Delete, Cut, Copy and Duplicate in the track menu act only on the one right-clicked, although right-clicking keeps them all picked | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1168 | Interface | Medium | When a script ends, the person's view and selection jump back to where they were when it started | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1169 | Interface | Medium | What a script did is judged by how many messages it collected, not by whether the Set changed | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1170 | Interface | Medium | Ctrl+C, Ctrl+X and Ctrl+V do nothing in the popped-out Script window | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1171 | Interface | Medium | Output that contains line breaks breaks the Script window's output list | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1174 | Interface | Medium | Unsaved script text is thrown away without a question | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1176 | Interface | Medium | A Rename dialog left open while a Set finishes loading renames something in the new Set | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:18 |  |
| 1177 | Interface | Medium | Extract Chain puts its new track in the wrong place when groups are involved | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:01 |  |
| 1178 | Interface | Medium | Presets, grooves, tunings and Sets in a folder added to the browser can't be loaded | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:43 |  |
| 1179 | Interface | Medium | The browser's All section hides samples that share a file name | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:43 |  |
| 1180 | Interface | Medium | Clicking an effect on a drum kit's return chain does nothing while the Pad Panel is hidden | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:43 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 1045 | Interface | Low | Feature: a Script window where the person and the AI write and run the same scripts | Fixed, not yet verified | 2026-12-28 20:38 | 2026-12-29 20:00 |  |
| 1145 | Interface | Low | The playhead over an unlinked clip envelope shows the wrong place | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1158 | Interface | Low | A pasted clip can play with another groove than the one it was copied with | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1159 | Interface | Low | A script's time edit (Insert, Delete or Paste Time) can be undone on frozen tracks when the script is applied | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1163 | Interface | Low | Add Point Here on an automation lane puts the point under the menu item instead of where the person right-clicked | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1165 | Interface | Low | Save as Default Track on a frozen track saves an empty audio track as the default | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:30 |  |
| 1166 | Interface | Low | Actions that change nothing still add an undo step, mark the Set modified and clear Redo | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1172 | Interface | Low | The error message pops up on the wrong line | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1173 | Interface | Low | The red error mark stays at its old line number after the script is changed, so it points at innocent code | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 1175 | Interface | Low | Some scripts listed in the Saved menu can't be opened, or open a different file | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 14:04 |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 1103 | Instruments and effects | Medium | An export or freeze loses the Convolution Reverb's sound while one of its controls is automated | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:04 |  |
| 1104 | Instruments and effects | Medium | Switching a band off in the Three-Band EQ hardly removes it, and Three-Band Dynamics (src/fx3.rs:596) barely controls its low band | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1105 | Instruments and effects | Medium | Velocity does nothing on the Hi-Hat, Cymbal and Clap Synths, and nothing on the Snare Synth's noise | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1106 | Instruments and effects | Medium | String Physics rings on after the key is let go, and Damping does almost nothing | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1107 | Instruments and effects | Medium | The Spectral Resonator doesn't ring at the pitch it is set to | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1108 | Instruments and effects | Medium | String Physics plays flat, more so the lower Brightness is and the higher the note | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1109 | Instruments and effects | Medium | The Resonators ring out of tune on higher notes, and Color changes their pitch | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1110 | Instruments and effects | Medium | Switching Grain Studio's Filter off almost silences it when the filter type is HP 12 or BP 12 | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1111 | Instruments and effects | Medium | Bass Mono in the Stereo Utility leaves most of the bass in stereo | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1112 | Instruments and effects | Medium | The Stereo Widener's delayed right side can be lost after a short sound, then come out later in the wrong place (#657 again, in other devices) | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1114 | Instruments and effects | Low | Turning Freeze off in Spectral Delay replays old sound from before the freeze | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1115 | Instruments and effects | Low | Auto Filter's synced Random LFO can skip a step and hold one value for two cycles | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1116 | Instruments and effects | Low | Stutter Repeat starts a repeat off its grid when the song loop jumps back | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1117 | Instruments and effects | Low | The Drum Sampler Kit cuts ringing hits with a click (#242 again, in another device) | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1118 | Instruments and effects | Low | Spectral Delay's Tilt and Spray stop working properly at long Delay Times | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1119 | Instruments and effects | Low | The Wavetable Synth lets part of its sound past the filter and the velocity | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 1120 | Instruments and effects | Low | A controller's NRPN data can change the pitch-bend range | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:14 |  |
| 1121 | Instruments and effects | Low | A long held Cycle Blend note in Loop mode drifts in speed and finally stops moving | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:28 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed in part | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 1086 | Tests and startup | Low | Ctrl+C in the console ends only `ablecraft-cli`, and the AbleCraft it started keeps running unseen | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 15:43 |  |
| 1181 | Tests and startup | Low | `--profile` reports the sample instruments as costing almost nothing | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:43 |  |
| 1182 | Tests and startup | Low | An empty ABLECRAFT_WRITE_GOLDEN_ONLY turns the device sound test off and it still passes | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:43 |  |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 1184 | Build and release | High | Uninstalling on Windows can delete every script the person wrote and saved, without saying so | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 342 | Build and release | Medium | Installing a newer version gives no update prompt, and the install location is not remembered | Fixed, not yet verified | 2026-12-04 12:58 | 2026-12-09 06:10 |  |
| 428 | Build and release | Medium | On macOS, double-clicking a .ablecraft or .als file does not open it | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 20:03 |  |
| 700 | Build and release | Low | On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it) | Fixed, not yet verified | 2026-12-17 22:58 | 2026-12-20 19:17 |  |
| 558 | Build and release | Medium | The Windows installer won't build for a pre-release version | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 559 | Build and release | Medium | Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it) | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 689 | Build and release | Medium | A Linux update can delete the program it has just installed when two paths name the same folder | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:05 |  |
| 1187 | Build and release | Medium | Changing the install folder during a Windows update leaves the old AbleCraft behind for good | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1188 | Build and release | Medium | Uninstalling on Windows while AbleCraft is open leaves the program behind and can bring the settings back | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1189 | Build and release | Medium | The downloads leave out the licence and credit files that the borrowed code requires | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 1183 | Build and release | Low | After a shallow clone is made whole, the program keeps showing Cargo.toml's base version | Fixed, not yet verified | 2026-12-30 13:32 | 2026-12-30 15:01 |  |
| 1191 | Build and release | Low | A source copy that is not its own git repository but sits inside another one gets a wrong version | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1192 | Build and release | Low | The C++ compiler check passes on systems where the build then fails | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1193 | Build and release | Low | Installing from the source folder can record a version the installed program doesn't have | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1186 | CI | Medium | Re-running a release that was interrupted can report success while the release stays hidden | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1190 | CI | Medium | One failed GitHub API call leaves the newest build not marked Latest, with no message | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 1185 | CI | Low | The newest commit's release can be dropped when an older run is re-run or Build is started by hand | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1090 | Files | High | Save Preset on a Multi Sampler, drum kit, rack or hosted plug-in says it saved, but the file lacks what makes the sound | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1087 | Files | Medium | An SFZ instrument that defines the same #define name again plays every part with the first value | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1088 | Files | Medium | SFZ instruments with keyswitches or controller-switched layers play all their articulations at once | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1089 | Files | Medium | A region's own `key=` is ignored when its group, master or global sets `lokey`/`hikey` | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1091 | Files | Medium | A `.ackit` kit whose samples are missing or unreadable loads with those pads empty and says nothing | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1092 | Files | Medium | Export Portable Set always ends with 'every sample is in its folder', even when samples were missing or couldn't be copied | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1093 | Files | Medium | Convert Melody / Harmony to MIDI gives notes at the file's pitch, not the pitch heard, when the audio clip is transposed | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:01 |  |
| 1095 | Files | Medium | A Set double-clicked while AbleCraft is closing can be lost | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1098 | Files | Medium | A huge file named `.sf2` is read whole into memory before anything checks it | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1099 | Files | Medium | Extract Groove takes the wrong feel from an audio clip that is warped or doesn't start at the file's beginning | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:01 |  |
| 1101 | Files | Medium | Sampled instruments that should die away while a key is held ring on at full level instead | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1102 | Files | Medium | SFZ instruments that rely on the loop stored in their WAV files don't loop properly | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1094 | Files | Low | A melody's repeated notes can overlap each other after Convert Melody | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:01 |  |
| 1096 | Files | Low | A Live Set's arrangement loop shorter than one beat opens as a one-beat loop | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1097 | Files | Low | An SFZ region switched off with `end=-1` plays its whole sample | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 14:30 |  |
| 1100 | Files | Low | Groove Pool's Global Amount above 100 % does nothing to MIDI clips' timing | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:01 |  |
| 1122 | Song model and editing | Medium | Consolidate (and Consolidate Time to New Scene) replaces audio with a silent clip while any return track is soloed | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1123 | Song model and editing | Medium | Consolidating audio clips loses their clip envelopes for device controls, and bakes return effects into the sample when they have a Send envelope | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 14:04 |  |
| 1124 | Song model and editing | Medium | A damaged or hostile Set file can still send infinite levels to the engine and the mix | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1125 | Song model and editing | Medium | A deactivated note still bends the notes that are playing | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1126 | Song model and editing | Medium | A duplicated or pasted group with a frozen track in it keeps that track's sidechain on the original group's tracks | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1127 | Song model and editing | Medium | Soloing a MIDI track that plays another track's instrument gives silence | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1128 | Song model and editing | Medium | After an end track of an Arrangement time selection is moved, the selection grows over tracks that were never selected | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1133 | Song model and editing | Medium | Slice to New MIDI Track cuts the wrong stretch of an unwarped Arrangement clip when the Set has a tempo lane | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1134 | Song model and editing | Medium | Recording audio while a tempo lane plays trims and places the take wrongly | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1136 | Song model and editing | Medium | A Set slower than 60 or faster than 240 BPM changes speed as soon as it gets a tempo lane | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1137 | Song model and editing | Medium | With Tempo Follower on, the Set can stay at a wrong tempo although the beat is heard clearly | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1113 | Song model and editing | Low | Three note tools treat switched-off notes as if they were playing | Fixed, not yet verified | 2026-12-30 13:17 | 2026-12-30 15:01 |  |
| 1129 | Song model and editing | Low | Slice to New MIDI Track ignores the clip's Gain, Transpose and Detune, so the slices play at another level and pitch than the clip | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1130 | Song model and editing | Low | Consolidating MIDI clips that share a groove can move the swing to the wrong steps | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1131 | Song model and editing | Low | Consolidate squeezes a note's expression curves when the note is cut at the loop's turn or the clip's end | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1132 | Song model and editing | Low | Ungrouping a rack that is switched off turns its effects on without a word | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1135 | Song model and editing | Low | A warped Multi Sampler zone can take its tempo from a folder's name instead of the sample's | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:01 |  |
| 1138 | Song model and editing | Low | The Navigate menu's Previous and Next can select a track that isn't shown | Fixed, not yet verified | 2026-12-30 13:26 | 2026-12-30 15:18 |  |
| 1194 | Tools and check scripts | Low | The MCP check can still hang for good when AbleCraft stops answering | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1195 | Code quality | Low | Two doc comments from the latest fixes sit on the wrong item. single.rs:524-526 describes read_handover (line 533, now without a doc) but sits on the test-only static READ_BEGAN added for #1035; transform.rs:638-639 describes generators_stop_at_their_limits (line 664, now without a doc) but sits on chop_and_ornament_stop_at_the_limit added for #1040 | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1196 | Code quality | Low | with_includes repeats parse's #define reading, its limits and its longest-name-first order | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 14:30 |  |
| 1197 | Code quality | Low | The Script window copies the Console's pop-out window shell and its Pop Out/Dock and close buttons. script_window (scripteditor.rs:142-158) matches console_window (console.rs:181-197) except for id, title, sizes and the contents called; the right-hand button block (scripteditor.rs:179-187) matches the one in console_contents apart from its hint texts | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 14:04 |  |
| 1198 | Code quality | Low | The Script window's two test modules each define app_with_set and output. scripteditor.rs:417-430 repeats scriptview.rs:578-588 and 607-609; output is identical and app_with_set differs only in having one MIDI track instead of two | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 14:04 |  |
| 1199 | Code quality | Low | The held-Nudge test writes out the 'another thread holds the engine's lock' code that frame_while_locked in the same module already has. dialogs.rs:1363-1371 repeats dialogs.rs:1305-1313 line for line, and both end with the same release and join | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1200 | Code quality | Low | The first two install.sh tests build the same fake download folder and run the script with the same Command set-up. desktop.rs:345-357 repeats desktop.rs:301-316 (folders, install.sh, the two desktop files, the icon, the program and its mode), and both run closures set the same HOME, XDG and stdin options and the same success check | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1201 | Code quality | Low | Eight stranded doc paragraphs in the engine and sound code sit on the wrong item | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1202 | Code quality | Low | Four doc paragraphs are left over from older code and describe nothing that follows. engine.rs:1882-1884 (a rack switched off lets go) sits on chain_note_offs, though let_go (1960) has its own doc saying this; engine.rs:5561-5562 describes chain_rt keeping `old` devices, which its next paragraph replaced with `pool`; app.rs:716-717 is an older version of the bottom_hidden_info text right below it; controlbar.rs:1224 says bbs_text draws a field, but it only returns text and the drawing is bbs_field (145), which has its own doc | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1203 | Code quality | Low | About 20 stranded doc paragraphs in the interface, file, model and MCP code sit on the wrong item | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1204 | Code quality | Low | Eleven stranded doc paragraphs sit on the wrong test item | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (29)
- [Security and network](review/security-and-network.md) (12)
- [MIDI](review/midi.md) (5)
- [Interface](review/interface.md) (49)
- [Files](review/files.md) (16)
- [Instruments and effects](review/instruments-and-effects.md) (19)
- [Song model and editing](review/song-model-and-editing.md) (18)
- [Tests and startup](review/tests-and-startup.md) (5)
- [Build and release](review/build-and-release.md) (21)
- [CI](review/ci.md) (5)
- [Tools and check scripts](review/tools-and-check-scripts.md) (1)
- [Code quality](review/code-quality.md) (10)
