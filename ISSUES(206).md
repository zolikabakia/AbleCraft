# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(206).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 1530 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 194 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 1 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 11 | Nothing to verify yet |
| Numbered findings | 1736 | 1530 fully verified (88 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #908-910. Cycle 8 medium review 2026-12-23, `0b39e885`: #967-970. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1046-1072. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1212-1227. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1324-1339. Cycle 17 medium review 2026-12-31 04:05 UTC, `4585f069`: #1420-1427. Cycle 18 medium review 2026-12-31 08:20 UTC, `486c0b95`: #1501-1513. Cycle 19 medium review 2026-12-31 20:32 UTC, `5d937348`: #1580-1586. |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #911-912. Cycle 8 medium review 2026-12-23, `0b39e885`: #971-972. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1073-1086. Cycle 15 medium review 2026-12-30 18:52 UTC, `82bcaf2f`: #1228-1232. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1340-1342. Cycle 17 medium review 2026-12-31 04:04 UTC, `4585f069`: #1428-1431. Cycle 18 medium review 2026-12-31 08:20 UTC, `486c0b95`: #1514-1524. Cycle 19 medium review 2026-12-31 20:32 UTC, `5d937348`: #1587-1589. |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847 Cycle 7 medium review 2026-12-23, `7bd598e7`: #913-914; #932-933 held back (#829, #847 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #973-975; #932 still present. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1087-1102. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1233-1245. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1343-1359. Cycle 17 medium review 2026-12-31 04:18 UTC, `4585f069`: #1432-1443. Cycle 18 medium review 2026-12-31 08:29 UTC, `486c0b95`: #1525-1536. Cycle 19 medium review 2026-12-31 20:42 UTC, `5d937348`: #1590-1600. |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849 Cycle 7 medium review 2026-12-23, `7bd598e7`: #915-919. Cycle 8 medium review 2026-12-23, `0b39e885`: #976. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1103-1121. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1246-1253. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1360-1369. Cycle 17 medium review 2026-12-31 04:18 UTC, `4585f069`: #1444-1453. Cycle 18 medium review 2026-12-31 08:29 UTC, `486c0b95`: #1537-1542. Cycle 19 medium review 2026-12-31 20:42 UTC, `5d937348`: #1601-1605. |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #920 held back (#811 again), #921-922; #850 still present. Cycle 8 medium review 2026-12-23, `0b39e885`: #981 held back (#665 again); #851's cause found (note in its section). Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1122-1138. Cycle 15 medium review 2026-12-30 19:01 UTC, `82bcaf2f`: #1254-1261. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1384-1392. Cycle 17 medium review 2026-12-31 04:26 UTC, `4585f069`: #1454-1464. Cycle 18 medium review 2026-12-31 08:38 UTC, `486c0b95`: #1543-1550. Cycle 19 medium review 2026-12-31 20:49 UTC, `5d937348`: #1606-1611. |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality Cycle 7 medium review 2026-12-23, `7bd598e7`: #923-926; #934-937 held back (#855, #618/#538, #669, #815 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #977-979; #982 held back (#541 again); #937 still present. Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1139-1166. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1262-1282. Cycle 16 medium review 2026-12-31 00:40 UTC, `f6caacae`: #1370-1383. Cycle 17 medium review 2026-12-31 04:26 UTC, `4585f069`: #1465-1474. Cycle 18 medium review 2026-12-31 08:38 UTC, `486c0b95`: #1551-1558. Cycle 19 medium review 2026-12-31 20:49 UTC, `5d937348`: #1612-1619. |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #927-929. Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1167-1180. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1283-1301. Cycle 16 medium review 2026-12-31 00:50 UTC, `f6caacae`: #1393-1395. Cycle 17 medium review 2026-12-31 04:31 UTC, `4585f069`: #1475-1485. Cycle 18 medium review 2026-12-31 08:43 UTC, `486c0b95`: #1559-1563. Cycle 19 medium review 2026-12-31 21:03 UTC, `5d937348`: #1620-1651. |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #938 held back (#867 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #980; #938 still present. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1181-1183. Cycle 15 medium review 2026-12-30 19:16 UTC, `82bcaf2f`: #1302-1304. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1396-1397. Cycle 17 medium review 2026-12-31 04:25 UTC, `4585f069`: #1486-1487. Cycle 18 medium review 2026-12-31 08:43 UTC, `486c0b95`: #1564-1567. Cycle 19 medium review 2026-12-31 20:56 UTC, `5d937348`: #1652-1663. |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important Cycle 7 medium review 2026-12-23, `7bd598e7`: #930-931; #939 held back (#100 again). Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:36 UTC, `0d6b2dbd`: #1184-1194. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1305-1310. Cycle 16 medium review 2026-12-31 00:56 UTC, `f6caacae`: #1398-1400. Cycle 17 medium review 2026-12-31 04:31 UTC, `4585f069`: nothing. Cycle 18 medium review 2026-12-31 08:49 UTC, `486c0b95`: nothing. Cycle 19 medium review 2026-12-31 21:03 UTC, `5d937348`: #1664-1678. |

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
move the finding to `FIXED.md`. On 2027-01-01 the list holds 9 High, 68 Medium and 129 Low findings
and 0 Info: 11 open, 1 fixed in part and 194 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

The fixes no test can show (they need hardware, a Mac, the installer, a GitHub event or the person's
go-ahead) have a try-out each in [`docs/TRY-OUTS.md`](docs/TRY-OUTS.md); keep it in step too.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1586 | Audio engine | High | "Main mix and each track" writes a silent file, with no warning, for a track set to Ext | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 1052 | Audio engine | Medium | Sound card input never comes back after its device is unplugged | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 16:56 |  |
| 1334 | Audio engine | Medium | On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1335 | Audio engine | Medium | On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1506 | Audio engine | Medium | With a negative Track Delay in the Set, the metronome runs ahead of the music | Fixed, not yet verified | 2026-12-31 08:20 | 2026-12-31 23:38 |  |
| 1580 | Audio engine | Medium | A note can hang until Stop when two notes of the same pitch in a clip begin on the same frame | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1581 | Audio engine | Medium | Drawing a Transposition envelope on an unwarped audio clip makes the audio race, run backwards or jump instead of gliding in pitch | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1582 | Audio engine | Medium | MIDI Humanize can silence a looping sustained note shortly after it restarts | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1583 | Audio engine | Medium | Volume, pan and send automation is heard early whenever Delay Compensation makes the tracks wait | Fixed, not yet verified | 2026-12-31 20:32 | 2026-12-31 23:38 |  |
| 1585 | Audio engine | Medium | Clicking the launch button of a deactivated Gate or Repeat clip stops the clip that is playing on that track | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1736 | Audio engine | Medium | A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened | Open | 2027-01-01 02:21 |  |  |
| 1679 | Audio engine | Low | The Tempo Follower hears a damaged input when the sound card's buffer isn't a multiple of 64 frames | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1680 | Audio engine | Low | CC Control inside an instrument rack's chain sends its messages in the reverse order from one on the track | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1681 | Audio engine | Low | A burst of controller messages can make the audio thread ask the system for memory, which can cause a dropout | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 00:24 |  |
| 1588 | Security and network | Medium | With Start/Stop Sync on, a copy that is only joining a Network Sync session can start playing by itself | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 1684 | Security and network | Low | An assistant connected through `--mcp-stdio` gets no answer to anything else while one call is waiting | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1685 | Security and network | Low | Each run that scans plug-ins leaves an empty `plugin-scan-<process id>.lock` file in AbleCraft's folder for good | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1686 | Security and network | Low | On the stdio MCP server, a settings tool called with nothing to change still reports success and adds an undo step, so the next `undo` appears to do nothing | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1687 | Security and network | Low | When an assistant adds a clip to a scene slot that already holds one, the old clip is replaced and the answer only says the new one was put there | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1688 | Security and network | Low | `add_clip` ignores `length_bars` when a `scene` is given and does not say so | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1689 | Security and network | Low | `set_clip_notes` drops a `bars` value below 0.25 without saying so and leaves the clip's length as it was, while `add_clip` raises such a value to 0.25 | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1690 | Security and network | Low | Assistants and the control channel are told that Crop Clip and Create Follow Action Chain ran when the picked Session slot is empty and nothing was done | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1691 | Security and network | Low | A request over 1 MiB is turned down with an empty 413 answer, so through the bridge the assistant reads only "AbleCraft answered 413: " | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1732 | Security and network | Low | The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested | Open | 2026-12-31 22:59 |  |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 1584 | MIDI | Medium | Hardware following MIDI clock, and synths played through MIDI To, run ahead of the music by Delay Compensation's whole wait | Fixed, not yet verified | 2026-12-31 20:32 | 2026-12-31 23:38 |  |
| 1589 | MIDI | Medium | AbleCraft may never follow the tempo of MIDI clock that arrives in bunches, as it can from another program over a virtual MIDI port | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 1682 | MIDI | Low | Importing a damaged or cut-off MIDI file, or one past the reader's event limit, says it was imported and doesn't mention that part of it is missing | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1683 | MIDI | Low | Import MIDI File never mentions a file's time signature when it differs from the Set's, although it does mention a different tempo | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 1692 | MIDI | Low | A clip exported with Export MIDI Clip carries no time signature, so other programs open a 3/4 or 7/8 clip as 4/4 | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:09 |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-24 02:51 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 1085 | Interface | Medium | Keyboard shortcuts used in a plug-in's window also play notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1587 | Interface | Medium | The first CLAP or VST3 plug-in used in each run freezes the window while every installed plug-in of that format is loaded, not just the one needed | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 01:27 |  |
| 1593 | Interface | Medium | Loading a kit into a Drum Kit plays the new samples with the old kit's pad settings | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1611 | Interface | Medium | Ctrl+L in the Session View can switch on and move the Arrangement loop to a time selection that isn't on screen | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1612 | Interface | Medium | Pressing Undo on a control surface while the song plays with Automation Arm on writes the undone volume or pan move into the track's automation | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1613 | Interface | Medium | Recordings that could not be written to disk in one Set stay pending after another Set is opened | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1614 | Interface | Medium | Dragging a time selection in the Arrangement while the song plays makes playback jump to the start of the selection | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1615 | Interface | Medium | Group on a device silently stops the modulation on it | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1616 | Interface | Medium | A clip dragged over a neighbouring track and back to its own leaves its automation behind, although Lock Envelopes is off | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1617 | Interface | Medium | Clicking a key beside the note editor does not select the notes of that pitch; only a drag or a long press does | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1618 | Interface | Medium | Recording audio into a Session slot from a stopped transport can be cancelled at once, while the status says "Recording into the slot" | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1619 | Interface | Medium | After picking a device with Left or Right in the Device View, Delete, Copy, Cut and Duplicate can act on the selected clip and not on the highlighted device | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1620 | Interface | Medium | The picked choice of a segmented control becomes unreadable while the pointer is on it | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1621 | Interface | Medium | Extract Chain silently loses the automation and macro control of the chain's devices | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1622 | Interface | Medium | Edit > Duplicate is greyed out for things the command can duplicate | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1623 | Interface | Medium | Places at the bottom of the browser's sidebar can't be reached when they don't fit | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1624 | Interface | Medium | Added folders don't show up under Samples, though the Sound Libraries window says they do | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1625 | Interface | Medium | Nudging a drum pad's Transpose can jump it by up to two octaves | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1626 | Interface | Medium | The status bar's Clip Overview shows the wrong part of the sound for an audio clip that uses only part of its file | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1627 | Interface | Medium | The Auto Pan's display draws the wrong wave for five of its seven Waveform choices | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 1045 | Interface | Low | Feature: a Script window where the person and the AI write and run the same scripts | Fixed, not yet verified | 2026-12-28 20:38 | 2026-12-29 20:00 |  |
| 1578 | Interface | Low | Automation recorded by moving a control while the song plays is written at the transport's place, not where it is heard: with Delay Compensation's wait it lies that much late, as takes did before #1506/#1572 (older than this cycle; seen by reading only) | Fixed, not yet verified | 2026-12-31 13:24 | 2026-12-31 23:38 |  |
| 1628 | Interface | Low | The Clip Overview cuts off a clip that plays past its loop length | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1629 | Interface | Low | Hiding a filter group from the browser's menu leaves its picked tags active in the count | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1630 | Interface | Low | Slicing a long sample merges everything after the 92nd slice into one, without saying so | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1631 | Interface | Low | Dragging the S or E flag makes the region jump when Sample Start is above Sample End | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1632 | Interface | Low | Cycle Blend doesn't say when a source's sample file is missing | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1633 | Interface | Low | The manual's search never looks in the Device Reference | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1634 | Interface | Low | Fit to Scale can leave two identical notes on top of each other | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1635 | Interface | Low | Running a saved script from the list can do nothing without a word | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1636 | Interface | Low | A newly opened script shows the previous script's result | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1637 | Interface | Low | The question before replacing a saved script can name a script that doesn't exist | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1638 | Interface | Low | Dragging a short looped clip's End down can make it longer | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1639 | Interface | Low | Changing the Autosaves folder in Settings doesn't move this run's autosaves, and nothing says so | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1640 | Interface | Low | The MIDI Mappings window asks for a restart that isn't needed | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1641 | Interface | Low | Locate Missing Samples reports success when nothing was missing | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1642 | Interface | Low | Every audio file under Current Project is tagged as WAV. The rows get a fixed Format tag "WAV"; check whether `wav_files_cached` also returns the other audio types AbleCraft reads (`is_audio_ext`) | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1643 | Interface | Low | The recovery question reads wrongly for one minute, hour or day | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1644 | Interface | Low | On macOS the system menu bar never greys or ticks anything | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1645 | Interface | Low | Scrolling a rack's chain list or a sampler's zone list with a trackpad races to the end | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1646 | Interface | Low | Screen readers can't tell the Drum Synth's pads apart: all twelve are named "Pad" | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1647 | Interface | Low | Several controls that do nothing in the present mode are still drawn as active, with no reason in the Info View | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1648 | Interface | Low | The dynamics display draws a curve the device doesn't follow in two cases | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1649 | Interface | Low | The Tempo Echo's display puts Ping Pong repeats at the wrong times when the two sides differ | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1650 | Interface | Low | The shortcuts shown for the three clip editors don't do what their menu entries do | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 03:32 |  |
| 1693 | Interface | Low | In the console, a log message with line breaks can overlap the rows around it, or make the list jump while scrolling | Fixed, not yet verified | 2026-12-31 20:32 | 2027-01-01 03:32 |  |
| 1702 | Interface | Low | The grain instruments can show grains playing outside the chosen part of the sample | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 03:32 |  |
| 1713 | Interface | Low | Capture MIDI loses a note when the same pitch is held on two channels or two keyboards | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1714 | Interface | Low | A plug-in added inside a rack chain or a kit doesn't open its own window, though one added on the track does | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1717 | Interface | Low | Hot-Swap stops working when tracks are moved, added or deleted while it is on, and the next device goes to the wrong place | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1718 | Interface | Low | A right-click in the velocity or chance lane changes the notes under it | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1719 | Interface | Low | Painting across an existing note in Draw Mode puts a second note of the same pitch on top of it | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1720 | Interface | Low | Insert Scene from the keyboard or the Create menu puts the new scene at the end although a scene is picked | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1721 | Interface | Low | A MIDI effect that was grouped into a rack can't be moved left past another MIDI effect any more | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1722 | Interface | Low | On the Main track's automation lane the chooser lists Pan under "Devices" | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1723 | Interface | Low | Both crossfade assign buttons of a mixer strip are named "Crossfade B" to screen readers and anything else that reads control names | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1724 | Interface | Low | A picked track's name plate in the Arrangement stays light blue in every theme | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1725 | Interface | Low | After dragging a clip's edge, Paste can go to a different track from the clip just worked on | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 03:32 |  |
| 1731 | Interface | Low | Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise) | Open | 2026-12-31 22:59 |  |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 1601 | Instruments and effects | Medium | A ringing drum hit is cut dead with a click when Decay is turned or automated down | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1602 | Instruments and effects | Medium | The Auto Filter's Comb type can crackle or sound gritty while its frequency moves | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1604 | Instruments and effects | Medium | The Bus Compressor holds the sound down after a pause, however long the pause was | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1605 | Instruments and effects | Medium | Tempo Echo's Repitch glide never reaches a long delay time, and Freeze then dulls the sound | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1696 | Instruments and effects | Low | Spectral Blur can play old sound when its Low Freq or High Freq is opened up again | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1697 | Instruments and effects | Low | Pump clicks at the start of each step on a held sound | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1698 | Instruments and effects | Low | Stutter Repeat sounds gritty when Pitch is turned down | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1700 | Instruments and effects | Low | A fast sweep of the Auto Filter's Morph type can sound stepped | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1701 | Instruments and effects | Low | High notes on Mallet Physics can tick as their pitch bends | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1703 | Instruments and effects | Low | The later part of a long impulse response is resampled roughly | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1704 | Instruments and effects | Low | The Duo Synth's `reset` leaves the sustain pedal, the notes it holds and the queued notes as they were, while the instruments in src/inst.rs call `ev.let_go()` there (#1526) | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1705 | Instruments and effects | Low | Turning the grain Position to 100 % plays the start of the sample instead of its end | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1706 | Instruments and effects | Low | Some effects move at a different speed at another sample rate | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1707 | Instruments and effects | Low | High notes on the Duo Synth's Harmonic engine can tick as their pitch bends | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1591 | Tests and startup | Medium | `--export` still refuses a Set because of samples or plug-ins on a muted track, or on a muted rack chain, that the file would never contain | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed in part | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 1579 | Tests and startup | Low | No test covers Capture MIDI and the keys still held at Stop going by the place that is heard (src/app.rs:2687, 4676): with either put back to the transport's own place all recording and capture tests pass | Fixed, not yet verified | 2026-12-31 13:24 | 2026-12-31 23:38 |  |
| 1652 | Tests and startup | Low | Several sound tests pass when a device puts out NaN, because `f32::max` drops NaN and the largest value or difference stays 0 | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1653 | Tests and startup | Low | A `--stress`, `--profile` or `--bench` run can lose its whole report after many minutes of measuring | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1654 | Tests and startup | Low | `ablecraft --screenshot` ends with exit code 0 when no picture was written | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1655 | Tests and startup | Low | Every run of the test suite leaves three Freeze recordings of about 2 MB each on the disk for good | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1656 | Tests and startup | Low | The random-edit fuzz tests a track deletion that the app never makes | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1658 | Tests and startup | Low | Setting both golden variables records every device again, not only the ones named | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1660 | Tests and startup | Low | The fuzz's `check` accepts a Set in which a track has the same id as Main | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1661 | Tests and startup | Low | The stress report's table of edits counts edits that did nothing | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1662 | Tests and startup | Low | On Windows, error messages from `ablecraft.exe` may vanish when only standard output is redirected | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1709 | Tests and startup | Low | The filter-burst test passes a filter that gives infinity or NaN even at rest | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 04:13 |  |
| 1733 | Tests and startup | Low | Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice | Open | 2026-12-31 22:59 |  |  |
| 1734 | Tests and startup | Low | The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock | Open | 2026-12-31 22:59 |  |  |
| 1735 | Tests and startup | Low | Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock | Open | 2026-12-31 22:59 |  |  |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 1184 | Build and release | High | Uninstalling on Windows can delete every script the person wrote and saved, without saying so | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1305 | Build and release | High | Uninstalling on Windows can delete the script the person was still writing, although the question says their scripts are not touched | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 20:35 |  |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 342 | Build and release | Medium | Installing a newer version gives no update prompt, and the install location is not remembered | Fixed, not yet verified | 2026-12-04 12:58 | 2026-12-09 06:10 |  |
| 428 | Build and release | Medium | On macOS, double-clicking a .ablecraft or .als file does not open it | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 20:03 |  |
| 700 | Build and release | Low | On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it) | Fixed, not yet verified | 2026-12-17 22:58 | 2026-12-20 19:17 |  |
| 558 | Build and release | Medium | The Windows installer won't build for a pre-release version | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 559 | Build and release | Medium | Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it) | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 13:10 |  |
| 689 | Build and release | Medium | A Linux update can delete the program it has just installed when two paths name the same folder | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 17:05 |  |
| 1187 | Build and release | Medium | Changing the install folder during a Windows update leaves the old AbleCraft behind for good | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1188 | Build and release | Medium | Uninstalling on Windows while AbleCraft is open leaves the program behind and can bring the settings back | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 16:56 |  |
| 1664 | Build and release | Medium | `sh install.sh --dir Apps` can install into the wrong place when the person's shell exports CDPATH. `cd "$2" && pwd` then searches CDPATH first and also prints the folder it found, so `bin_dir` holds two lines and may name another folder than the one `mkdir -p` just made | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 1307 | Build and release | Low | Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1308 | Build and release | Low | After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1657 | Build and release | Low | An incremental build can ship outdated licence texts in `--licences` and the About window | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1671 | Build and release | Low | Saying No to the installer can still leave a new empty folder behind | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1672 | Build and release | Low | `sh install.sh --dir FOLDER --remove` installs AbleCraft instead of removing it | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1673 | Build and release | Low | With an XDG folder variable that isn't a whole path, the installer writes into the folder it was started from | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 1185 | CI | Low | The newest commit's release can be dropped when an older run is re-run or Build is started by hand | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1310 | CI | Low | A deleted branch's fix-list issue can come back open and stay open | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1675 | CI | Low | A test or build that hangs in the Build workflow holds its runner for GitHub's default of 6 hours | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1676 | CI | Low | The fix list's links to ISSUES and FIXED.md are broken for branches with special characters in their name | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1530 | Files | Medium | The clip envelopes of an unwarped audio clip may run at the wrong speed | Open | 2026-12-31 08:29 |  |  |
| 1590 | Files | Medium | A Live Sampler whose zones are split by its sample selector plays every one of those layers at once on each note | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1592 | Files | Medium | Save Kit loses each pad's level, pan, mute, solo, tuning and choke group, and the pads' own effects, without saying so | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1594 | Files | Medium | A Live Simpler in Slice mode comes in as a plain Sampler that plays the whole sample from every key, with nothing said about it | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1595 | Files | Medium | A back-and-forth sustain loop in a Live Sampler with several samples turns into a plain forward loop without a word | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1596 | Files | Medium | A Live Drum Rack's macros are lost without being named, along with their mappings and automation | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1597 | Files | Medium | SFZ regions with a `volume` above 6 dB play too quietly | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1598 | Files | Medium | On Linux, new MIDI tracks made from a saved default track can stay silent on the external synth they are routed to | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1599 | Files | Medium | Convert Melody or Harmony can write wrong pitches for a Repitch clip when the song's tempo changes along the Arrangement | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1600 | Files | Medium | Saving a device preset or an extracted groove fails when the device or clip has a very long name | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1356 | Files | Low | On Windows, opening a Set from Explorer while the program runs may leave its window behind the others | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1531 | Files | Low | Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows | Open | 2026-12-31 08:29 |  |  |
| 1659 | Files | Low | Table headings in the PDF manual wrap onto a second line although the page has room | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 01:27 |  |
| 1694 | Files | Low | On Linux, a relative `XDG_DATA_HOME` or an empty `HOME` makes AbleCraft write its file-type files into whatever folder it was started from | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 01:27 |  |
| 1715 | Files | Low | Save a Copy says it worked although the copy names recordings that have no file | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 01:27 |  |
| 1716 | Files | Low | Export settings chosen for a stems export can be forgotten at the next start | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 01:27 |  |
| 1606 | Song model and editing | High | Consolidating a time range that begins in the middle of a held MIDI note silences the rest of that note | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 00:24 |  |
| 1607 | Song model and editing | High | Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did' | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 00:24 |  |
| 1603 | Song model and editing | Medium | Span's Legato cuts a sounding note short at a switched-off note | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1608 | Song model and editing | Medium | Consolidating audio clips that have a Pan clip envelope pans the result twice when the track isn't centred | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 02:22 |  |
| 1609 | Song model and editing | Medium | Slice to New MIDI Track gives slices of a Repitch-warped clip the wrong pitch | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 02:22 |  |
| 1610 | Song model and editing | Medium | Convert to MIDI and Slice to New MIDI Track make a clip with the wrong loop length when the source loop is shorter than a sixteenth note | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 02:22 |  |
| 1695 | Song model and editing | Low | Legato on part of a melody runs the last selected note over the notes after it | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1699 | Song model and editing | Low | Strum leaves a hole where a chord has a switched-off note | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1708 | Song model and editing | Low | Glue throws away the expression of the notes it joins on | Fixed, not yet verified | 2026-12-31 20:42 | 2027-01-01 02:22 |  |
| 1710 | Song model and editing | Low | Consolidating audio drops the clip's own time signature, while consolidating MIDI keeps it | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 02:22 |  |
| 1711 | Song model and editing | Low | After a take lane is deleted, the next one can get a name that another lane on the track already has | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 02:22 |  |
| 1651 | Code quality | Low | The Device Reference on GitHub is out of date, though its first lines say it always matches the program | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1663 | Code quality | Low | A test's description stands over the wrong test | Fixed, not yet verified | 2026-12-31 20:56 | 2027-01-01 04:13 |  |
| 1677 | Code quality | Low | A leftover comment describes the wrong function and says the opposite of what the code does | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1678 | Code quality | Low | The comment "GitHub issue bodies hold 65536 characters" sits behind the end of the `FIRST` lint list, where it makes no sense | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1712 | Code quality | Low | A comment in the Feature Showcase describes a device that isn't there | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 04:13 |  |
| 1726 | Code quality | Low | The new hosts_any(song) (src/main.rs:372-379, one caller at :345) does what model::has_hosted(song) already does (src/model.rs:4765, through missing::uses_plugins, src/missing.rs:389): both ask whether any track, return or Main holds a hosted plug-in, inside racks and kit returns too | Fixed, not yet verified | 2026-12-31 21:12 | 2027-01-01 04:13 |  |
| 1727 | Code quality | Low | The same six-frame pointer gesture (move to a point, press, one move, an empty frame, release, an empty frame) is written out four times in new tests: src/arrange.rs:4127-4132, the local closure `flick` at src/arrange.rs:4205-4213, src/view_tests.rs:488-493, and as an event list at src/view_tests.rs:552-554. testui::Harness has drag() (src/testui.rs:136), but that moves in eight steps, so it can't stand in | Fixed, not yet verified | 2026-12-31 21:12 | 2027-01-01 04:13 |  |
| 1728 | Code quality | Low | a_new_patch_is_where_a_control_goes_back_to (src/playback_tests.rs:746-755) repeats the ten set-up lines of a_plug_ins_control_goes_back_to_its_own_value (src/playback_tests.rs:689-698) line for line: a steady(1) Set with quant 0, a stereo_utility turned into the stand-in plug-in, its first control at 0 picked, an envelope at 0.9 on it in slot 0, fix, Rt::new | Fixed, not yet verified | 2026-12-31 21:12 | 2027-01-01 04:13 |  |
| 1729 | Code quality | Low | The new a_changing_tempo_leaves_no_jump_in_an_audio_clip builds its tempo lane by hand (src/playback_tests.rs:934-939): a point maker `pt`, and `norm`, which finds a tempo's lane value by trying up to a million values. model::tempo_lane (src/model.rs:952, for tests) takes (beat, BPM, curve) and uses tempo_to_norm | Fixed, not yet verified | 2026-12-31 21:12 | 2027-01-01 04:13 |  |
| 1730 | Code quality | Low | The doc comment of the new test helper heard_at (src/convert.rs:521-523) says 'placed at `offset` for `len` beats or in a slot', but the function has no `len`: its parameters are c, offset, beats and of | Fixed, not yet verified | 2026-12-31 21:12 | 2027-01-01 04:13 |  |
| 1665 | Tools and check scripts | Medium | The Linux feature check can say "all checks passed" although an MCP call was refused | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1666 | Tools and check scripts | Medium | The check's own `[level 0-3] [confirm 0/1]` arguments give a false FAIL for anything but level 3 with confirm 0 | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1667 | Tools and check scripts | Low | The MCP check can end in a Python traceback instead of its verdict, losing the failures it already collected | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1668 | Tools and check scripts | Low | A failed `initialize` is not counted as a failure | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1669 | Tools and check scripts | Low | The script says it checks that the undo's answer is "Undone.", but it never does | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1670 | Tools and check scripts | Low | A mistyped or failed step doesn't stop the run, although the header says "A step it doesn't know stops the run" | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |
| 1674 | Tools and check scripts | Low | The Windows program check fails a good build when its folder's path has an apostrophe | Fixed, not yet verified | 2026-12-31 21:03 | 2027-01-01 04:13 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (16)
- [Security and network](review/security-and-network.md) (11)
- [MIDI](review/midi.md) (9)
- [Interface](review/interface.md) (64)
- [Files](review/files.md) (16)
- [Instruments and effects](review/instruments-and-effects.md) (15)
- [Song model and editing](review/song-model-and-editing.md) (11)
- [Tests and startup](review/tests-and-startup.md) (17)
- [Build and release](review/build-and-release.md) (24)
- [CI](review/ci.md) (6)
- [Tools and check scripts](review/tools-and-check-scripts.md) (7)
- [Code quality](review/code-quality.md) (10)
