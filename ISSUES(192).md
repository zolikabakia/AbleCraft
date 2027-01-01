# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(192).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 1683 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 104 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 1 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 87 | Nothing to verify yet |
| Numbered findings | 1875 | 1683 fully verified (89 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #908-910. Cycle 8 medium review 2026-12-23, `0b39e885`: #967-970. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1046-1072. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1212-1227. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1324-1339. Cycle 17 medium review 2026-12-31 04:05 UTC, `4585f069`: #1420-1427. Cycle 18 medium review 2026-12-31 08:20 UTC, `486c0b95`: #1501-1513. Cycle 19 medium review 2026-12-31 20:32 UTC, `5d937348`: #1580-1586. Cycle 20 medium review 2027-01-01 06:19 UTC, `bdd3d5e2a`: #1750-1757. |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #911-912. Cycle 8 medium review 2026-12-23, `0b39e885`: #971-972. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1073-1086. Cycle 15 medium review 2026-12-30 18:52 UTC, `82bcaf2f`: #1228-1232. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1340-1342. Cycle 17 medium review 2026-12-31 04:04 UTC, `4585f069`: #1428-1431. Cycle 18 medium review 2026-12-31 08:20 UTC, `486c0b95`: #1514-1524. Cycle 19 medium review 2026-12-31 20:32 UTC, `5d937348`: #1587-1589. Cycle 20 medium review 2027-01-01 06:19 UTC, `bdd3d5e2a`: #1758-1768. |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847 Cycle 7 medium review 2026-12-23, `7bd598e7`: #913-914; #932-933 held back (#829, #847 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #973-975; #932 still present. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1087-1102. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1233-1245. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1343-1359. Cycle 17 medium review 2026-12-31 04:18 UTC, `4585f069`: #1432-1443. Cycle 18 medium review 2026-12-31 08:29 UTC, `486c0b95`: #1525-1536. Cycle 19 medium review 2026-12-31 20:42 UTC, `5d937348`: #1590-1600. Cycle 20 medium review 2027-01-01 06:31 UTC, `bdd3d5e2a`: #1769-1785. |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849 Cycle 7 medium review 2026-12-23, `7bd598e7`: #915-919. Cycle 8 medium review 2026-12-23, `0b39e885`: #976. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1103-1121. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1246-1253. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1360-1369. Cycle 17 medium review 2026-12-31 04:18 UTC, `4585f069`: #1444-1453. Cycle 18 medium review 2026-12-31 08:29 UTC, `486c0b95`: #1537-1542. Cycle 19 medium review 2026-12-31 20:42 UTC, `5d937348`: #1601-1605. Cycle 20 medium review 2027-01-01 06:31 UTC, `bdd3d5e2a`: #1786-1802. |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #920 held back (#811 again), #921-922; #850 still present. Cycle 8 medium review 2026-12-23, `0b39e885`: #981 held back (#665 again); #851's cause found (note in its section). Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1122-1138. Cycle 15 medium review 2026-12-30 19:01 UTC, `82bcaf2f`: #1254-1261. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1384-1392. Cycle 17 medium review 2026-12-31 04:26 UTC, `4585f069`: #1454-1464. Cycle 18 medium review 2026-12-31 08:38 UTC, `486c0b95`: #1543-1550. Cycle 19 medium review 2026-12-31 20:49 UTC, `5d937348`: #1606-1611. Cycle 20 medium review 2027-01-01 06:38 UTC, `bdd3d5e2a`: #1803-1812. |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality Cycle 7 medium review 2026-12-23, `7bd598e7`: #923-926; #934-937 held back (#855, #618/#538, #669, #815 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #977-979; #982 held back (#541 again); #937 still present. Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1139-1166. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1262-1282. Cycle 16 medium review 2026-12-31 00:40 UTC, `f6caacae`: #1370-1383. Cycle 17 medium review 2026-12-31 04:26 UTC, `4585f069`: #1465-1474. Cycle 18 medium review 2026-12-31 08:38 UTC, `486c0b95`: #1551-1558. Cycle 19 medium review 2026-12-31 20:49 UTC, `5d937348`: #1612-1619. Cycle 20 medium review 2027-01-01 06:38 UTC, `bdd3d5e2a`: #1813-1823. |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #927-929. Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1167-1180. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1283-1301. Cycle 16 medium review 2026-12-31 00:50 UTC, `f6caacae`: #1393-1395. Cycle 17 medium review 2026-12-31 04:31 UTC, `4585f069`: #1475-1485. Cycle 18 medium review 2026-12-31 08:43 UTC, `486c0b95`: #1559-1563. Cycle 19 medium review 2026-12-31 21:03 UTC, `5d937348`: #1620-1651. Cycle 20 medium review 2027-01-01 06:51 UTC, `bdd3d5e2a`: #1835-1857. |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #938 held back (#867 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #980; #938 still present. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1181-1183. Cycle 15 medium review 2026-12-30 19:16 UTC, `82bcaf2f`: #1302-1304. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1396-1397. Cycle 17 medium review 2026-12-31 04:25 UTC, `4585f069`: #1486-1487. Cycle 18 medium review 2026-12-31 08:43 UTC, `486c0b95`: #1564-1567. Cycle 19 medium review 2026-12-31 20:56 UTC, `5d937348`: #1652-1663. Cycle 20 medium review 2027-01-01 06:45 UTC, `bdd3d5e2a`: #1824-1834. |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important Cycle 7 medium review 2026-12-23, `7bd598e7`: #930-931; #939 held back (#100 again). Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:36 UTC, `0d6b2dbd`: #1184-1194. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1305-1310. Cycle 16 medium review 2026-12-31 00:56 UTC, `f6caacae`: #1398-1400. Cycle 17 medium review 2026-12-31 04:31 UTC, `4585f069`: nothing. Cycle 18 medium review 2026-12-31 08:49 UTC, `486c0b95`: nothing. Cycle 19 medium review 2026-12-31 21:03 UTC, `5d937348`: #1664-1678. Cycle 20 medium review 2027-01-01 06:51 UTC, `bdd3d5e2a`: #1858-1871. |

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
move the finding to `FIXED.md`. On 2027-01-01 the list holds 9 High, 90 Medium and 93 Low findings and 0 Info: 87 open, 1 fixed in part and 104 fixed and not yet verified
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
| 1052 | Audio engine | Medium | Sound card input never comes back after its device is unplugged | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 16:56 |  |
| 1334 | Audio engine | Medium | On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1335 | Audio engine | Medium | On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1736 | Audio engine | Medium | A CLAP plug-in whose delay depends on its settings is lined up wrongly by Delay Compensation, also right after its Set is opened | Open | 2027-01-01 02:21 |  |  |
| 1738 | Audio engine | Medium | An audio take begun within Delay Compensation's wait after the loop wraps, or after a move of the playhead, leaves out what was played to the sound from before it, while the MIDI take keeps it (said in the fix of #1506) | Open | 2027-01-01 06:11 |  |  |
| 1739 | Audio engine | Medium | `AudPos::wind_to` takes the mean of the Transposition envelope over the beats and multiplies it by all the seconds, which is right only at one tempo | Fixed, not yet verified | 2027-01-01 06:11 | 2027-01-01 08:14 |  |
| 1740 | Audio engine | Medium | Older than these fixes: a return's send to a later return is taken after the return's own Delay Compensation wait, and the later return waits again, so that sound comes late by the slowest return's hold-up | Fixed, not yet verified | 2027-01-01 06:11 | 2027-01-01 08:14 |  |
| 1751 | Audio engine | Medium | Starting, looping or moving the playhead in an unwarped audio clip with a detailed Transposition envelope can cause a dropout | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1752 | Audio engine | Medium | A positive Track Delay does nothing to a track that plays a hardware synth through MIDI To, although a negative one works | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1753 | Audio engine | Medium | Effects and modulators that follow the song's position (Pump, synced Auto Filter, Stutter, synced LFO) move ahead of the sound on groups, returns, Main and tracks taking audio from another, whenever Delay Compensation makes that sound wait | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1754 | Audio engine | Medium | A modulator mapped to a control inside a rack does nothing when that control is also mapped to one of the rack's macros | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1756 | Audio engine | Medium | Most timed MIDI effects ask for memory on the audio thread the first times they play, which the project's audio-thread rule in ISSUES(192).md forbids ('The audio thread never allocates') | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1759 | Security and network | Medium | An assistant or script that gives `add_clip` a negative bar overwrites what is at the start of the Arrangement | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1760 | Security and network | Medium | An assistant or script that selects an empty Session slot gets no slot selected, so its next action works on something else | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1762 | Security and network | Medium | One line that isn't valid UTF-8 ends the `--mcp-stdio` bridge for good | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1764 | Security and network | Medium | Settings > MCP promises that assistants never open AbleCraft's dialogs, but at 'Play & navigate' they can | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 1732 | Security and network | Low | The assistant server accepts more names for this computer than before (any 127.x.x.x, the long spelling of ::1), untested | Open | 2026-12-31 22:59 |  |  |
| 1761 | Security and network | Low | Notes written past a clip's end are counted as written but never play, and the answer doesn't say so | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1763 | Security and network | Low | A batch sent through the bridge gets no answer when AbleCraft can't be reached or MCP is off | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1765 | Security and network | Low | The Allow window tells the person the wrong way to take back an assistant's undo | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1766 | Security and network | Low | `ablecraft --mcp` still refuses requests that the running app takes since #1691 | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1768 | Security and network | Low | A script's error can be shown cut short and with the wrong line marked | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 1750 | MIDI | Medium | A track set to play early on a hardware synth loses its lead, and an External Instrument plays late, when another track sends to the same MIDI port and channel with a longer wait | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1755 | MIDI | Medium | Changing a track's MIDI To port or channel while a note with expression plays leaves the old hardware synth bent and with a 12-semitone bend range, and the new one plays the bends at the wrong size | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1758 | MIDI | Medium | An external MIDI clock at the slowest tempos is never followed | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 1813 | Interface | High | Pressing Stop (Space, a mapped key, a control surface, MIDI clock Stop or Network Sync) while recording audio into a Session slot starts playback again at once | Fixed, not yet verified | 2027-01-01 06:38 | 2027-01-01 07:12 |  |
| 1815 | Interface | High | A recording that couldn't be written to disk can be lost for good when its clip is on the clipboard | Fixed, not yet verified | 2027-01-01 06:38 | 2027-01-01 07:12 |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-24 02:51 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 1085 | Interface | Medium | Keyboard shortcuts used in a plug-in's window also play notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1814 | Interface | Medium | After Freeze, Flatten or Bounce Track in Place, a track's Pan knob and Pan automation do nothing in the whole Arrangement if just one of its clips had a Pan envelope | Fixed, not yet verified | 2027-01-01 06:38 | 2027-01-01 08:14 |  |
| 1816 | Interface | Medium | With Automation Arm on and Delay Compensation waiting, a fader or pan held over the loop's end jumps back to its old value at the start of each pass | Fixed, not yet verified | 2027-01-01 06:38 | 2027-01-01 08:14 |  |
| 1817 | Interface | Medium | Grouping a device into a rack while Hot-Swap is on makes the next preset land in the wrong place, and for an instrument it replaces the whole new rack | Open | 2027-01-01 06:38 |  |  |
| 1819 | Interface | Medium | Dragging a note's left edge earlier can run it over the note before it on the same pitch | Open | 2027-01-01 06:38 |  |  |
| 1820 | Interface | Medium | With Network Sync on, Session Record from a stopped transport can leave the Arrangement out of step with the other copies | Open | 2027-01-01 06:38 |  |  |
| 1821 | Interface | Medium | A clip, locator, loop brace or time selection being dragged in the Arrangement can jump to the start of the song when the pointer leaves the window | Open | 2027-01-01 06:38 |  |  |
| 1822 | Interface | Medium | While the song plays with Delay Compensation, Next Locator can skip the locator about to be heard, and Previous Locator can go to one not heard yet | Fixed, not yet verified | 2027-01-01 06:38 | 2027-01-01 08:14 |  |
| 1823 | Interface | Medium | A quick drag across a take lane comps from the wrong place: it starts where the pointer had got to when the drag was recognised, not where the mouse went down | Open | 2027-01-01 06:38 |  |  |
| 1835 | Interface | Medium | In the browser's Samples list a file can appear twice, and the Down arrow then sticks on it | Fixed, not yet verified | 2027-01-01 06:51 | 2027-01-01 08:14 |  |
| 1836 | Interface | Medium | Fit to Scale can delete a note you hear because a switched-off note is in its way | Fixed, not yet verified | 2027-01-01 06:51 | 2027-01-01 08:14 |  |
| 1839 | Interface | Medium | Samples from added folders show only their bare file name, so files with the same name in different folders can't be told apart | Fixed, not yet verified | 2027-01-01 06:51 | 2027-01-01 08:14 |  |
| 1842 | Interface | Medium | A short trackpad swipe over the tempo, the time signature or a position field in the control bar changes it by many steps | Open | 2027-01-01 06:51 |  |  |
| 1845 | Interface | Medium | Removing the folder that is open in the browser leaves its files listed with nothing picked in the sidebar | Open | 2027-01-01 06:51 |  |  |
| 1846 | Interface | Medium | Grabbing an EQ band's handle a little off its centre makes the band jump as the drag starts | Open | 2027-01-01 06:51 |  |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 1045 | Interface | Low | Feature: a Script window where the person and the AI write and run the same scripts | Fixed, not yet verified | 2026-12-28 20:38 | 2026-12-29 20:00 |  |
| 1731 | Interface | Low | Pressing Alt while a trackpad scroll coasts stops the scroll dead, and Shift turns it sideways (try-out CL 3 says otherwise) | Open | 2026-12-31 22:59 |  |  |
| 1746 | Interface | Low | Some controls drawn once per row still have one name for all: a rack's Chain Activator and Chain Solo (201), the clip panel's Section Title and Section Fold (src/clippanel.rs 276), a kit chain's Choke (src/kitview.rs 360) and the Arrangement's Fold Group (src/arrange.rs 2697) | Open | 2027-01-01 06:11 |  |  |
| 1767 | Interface | Low | Two plug-ins can still have the same name in the browser, though the doc comment on `plugin_labels` says copies can be told apart | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1810 | Interface | Low | Automation Mode can stay switched on with no automation lane showing | Open | 2027-01-01 06:38 |  |  |
| 1818 | Interface | Low | Double-clicking in the note editor can put a second note of the same pitch on top of one already in that grid step | Open | 2027-01-01 06:38 |  |  |
| 1837 | Interface | Low | A script that doesn't compile now shows its error in the dim colour instead of red | Fixed, not yet verified | 2027-01-01 06:51 | 2027-01-01 08:14 |  |
| 1838 | Interface | Low | The Script window can keep saying "Not run: ..." after an AI assistant's later run has worked | Fixed, not yet verified | 2027-01-01 06:51 | 2027-01-01 08:14 |  |
| 1840 | Interface | Low | A script just opened can be shown as failed, or as done, because of the script that was running before it | Open | 2027-01-01 06:51 |  |  |
| 1841 | Interface | Low | After Use It takes the assistant's version of a script, the old script's result and error still stand over the new text | Open | 2027-01-01 06:51 |  |  |
| 1843 | Interface | Low | Invert can leave two notes stacked on the same pitch and start | Open | 2027-01-01 06:51 |  |  |
| 1844 | Interface | Low | Dragging Length down on a very short loop makes the loop longer | Open | 2027-01-01 06:51 |  |  |
| 1847 | Interface | Low | A new macro variation can get a name that is already in use | Open | 2027-01-01 06:51 |  |  |
| 1848 | Interface | Low | The Chorus sweep picture jumps while Rate is turned, and snaps back to its start when the sound stops | Open | 2027-01-01 06:51 |  |  |
| 1849 | Interface | Low | Slice can give the wrong reason when it does nothing | Open | 2027-01-01 06:51 |  |  |
| 1850 | Interface | Low | Edit > Solo Track is greyed while a return track is selected, although the command works there | Open | 2027-01-01 06:51 |  |  |
| 1851 | Interface | Low | Samples may make the window slow with big sample folders | Open | 2027-01-01 06:51 |  |  |
| 1852 | Interface | Low | Settings can call the Autosaves folder "new" when it is really the usual one that couldn't be opened | Open | 2027-01-01 06:51 |  |  |
| 1853 | Interface | Low | Several browser texts still say only WAV files work, though the lists show every audio format AbleCraft reads | Open | 2027-01-01 06:51 |  |  |
| 1854 | Interface | Low | On a Mac the control bar shows the wrong shortcut keys | Open | 2027-01-01 06:51 |  |  |
| 1855 | Interface | Low | Export can say a short loop is "0 bars" long | Open | 2027-01-01 06:51 |  |  |
| 1856 | Interface | Low | When exactly one slice is left over, the message reads "the last 1 slices had no key left and are not there" | Open | 2027-01-01 06:51 |  |  |
| 1857 | Interface | Low | In the MIDI Mappings window, the ✕ button's hover text says "Unmap this key" although it removes a MIDI control | Open | 2027-01-01 06:51 |  |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 1786 | Instruments and effects | Medium | In Grain Cloud, reversed grains at Position 0 % play the end of the sample instead of its start | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1787 | Instruments and effects | Medium | Cycle Blend cuts samples pitched below 50 Hz or above 1 kHz into the wrong cycles, so they play out of tune or garbled | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1788 | Instruments and effects | Medium | Turning up Grain Delay's Frequency from a low value can leave a hole in the delayed sound for up to about a second | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1789 | Instruments and effects | Medium | Some effects sound different at another sample rate, or when Hi-Quality is switched on, because amounts are fixed in samples | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1790 | Instruments and effects | Medium | Switching the Auto Filter back to its Comb type plays a moment of old sound | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1791 | Instruments and effects | Medium | With At the End on Loop, a held Cycle Blend note can click each time its curves come round | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1792 | Instruments and effects | Medium | With every voice in use, a new note cuts the oldest one off dead, which can click | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1793 | Instruments and effects | Medium | Key pressure (polyphonic aftertouch) from a keyboard does nothing on the granular instruments | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1794 | Instruments and effects | Medium | At high sample rates the Frequency Shifter no longer shifts bass cleanly: a second copy, shifted the other way, is heard with it | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1795 | Instruments and effects | Medium | High notes on the FM Synth can carry harsh, out-of-tune tones | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1796 | Instruments and effects | Medium | An impulse response recorded at a higher sample rate than the Set can sound harsher than the file | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1797 | Instruments and effects | Medium | In long bars at a slow tempo, bar-synced times are cut short and fall out of time | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1800 | Instruments and effects | Low | Grain Studio's Loop mode is about 3 dB quieter than Classic at the same settings | Open | 2027-01-01 06:31 |  |  |
| 1801 | Instruments and effects | Low | Resetting the Saturating Limiter leaves a little of the old sound in its Color filters | Open | 2027-01-01 06:31 |  |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed in part | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 1733 | Tests and startup | Low | Test each_allow_runs_only_the_script_it_showed can fail on a busy computer: it expects the script to end in its first 12 ms slice | Open | 2026-12-31 22:59 |  |  |
| 1734 | Tests and startup | Low | The two endless-loop script tests can fail on a busy computer: their 200 and 250 ms limits go by the clock | Open | 2026-12-31 22:59 |  |  |
| 1735 | Tests and startup | Low | Four Script window tests can fail on a very busy computer: a script's 10 s limit goes by the clock | Open | 2026-12-31 22:59 |  |  |
| 1741 | Tests and startup | Low | `a_take_begun_while_playing_keeps_what_was_played` passes with `p.count_in.is_some()` taken out of `played_on` | Open | 2027-01-01 06:11 |  |  |
| 1742 | Tests and startup | Low | `a_looped_note_sounds_on_behind_effects_that_move_it` passes with `again_after_its_off` taken out of MIDI Echo (src/engine.rs:2362) | Open | 2027-01-01 06:11 |  |  |
| 1743 | Tests and startup | Low | `a_clock_in_bunches_is_followed` passes with the longer count for bunched clocks (`if bunched { 49 } else { 25 }`) taken out | Open | 2027-01-01 06:11 |  |  |
| 1744 | Tests and startup | Low | `a_move_is_written_where_it_is_heard` passes with `write_rides` back at the transport's own place, and no test covers the locator (`App::locator_beat`, src/app.rs): only `ride_frame` is held | Open | 2027-01-01 06:11 |  |  |
| 1745 | Tests and startup | Low | `a_plug_in_is_found_without_a_scan` calls `reach`, not `create`: it passes with `reach_here(id)?` taken out of `create`, and no test loads one real bundle through `know` | Open | 2027-01-01 06:11 |  |  |
| 1748 | Tests and startup | Low | Each run of the tests leaves empty files in the temp folder for good: 19 single-*.lock on Windows, 16 and some 15 ablecraft-test-*.sock on Linux | Open | 2027-01-01 06:11 |  |  |
| 1749 | Tests and startup | Low | The Sample End test still takes NaN for silence (f32::max over the device's own output), as do some silence checks on the engine's output, though #1652's Fixed line says all such tests were changed | Open | 2027-01-01 06:11 |  |  |
| 1824 | Tests and startup | Low | An error message sent to a closed pipe still ends the program with a panic and exit code 101 instead of its own code | Open | 2027-01-01 06:45 |  |  |
| 1826 | Tests and startup | Low | The stress report still counts devices that were refused as edits made | Open | 2027-01-01 06:45 |  |  |
| 1827 | Tests and startup | Low | The Delay Compensation tests pass when the delayed sound is NaN. `differs` keeps only blocks where `(a - b).abs() > by`, which is false for NaN. Both `the_mixer_moves_with_the_sound_it_holds` and `an_export_moves_its_mixer_with_the_sound` rest on it | Open | 2027-01-01 06:45 |  |  |
| 1828 | Tests and startup | Low | The same tests overlook up to 12 wrong blocks anywhere in the sound, as long as none of them are neighbours | Open | 2027-01-01 06:45 |  |  |
| 1829 | Tests and startup | Low | `a_delay_turned_while_it_sounds_doesnt_crackle` passes when one channel's sound is broken | Open | 2027-01-01 06:45 |  |  |
| 1830 | Tests and startup | Low | `a_reset_lets_the_pedal_up` says it covers every instrument, but never checks that one makes a sound | Open | 2027-01-01 06:45 |  |  |
| 1831 | Tests and startup | Low | `two_notes_on_one_frame_both_end` passes when one of the two notes is never played | Open | 2027-01-01 06:45 |  |  |
| 1832 | Tests and startup | Low | `a_new_autosaves_folder_waits_for_the_next_start` doesn't test its 'nothing changed' half | Open | 2027-01-01 06:45 |  |  |
| 1833 | Tests and startup | Low | `the_linux_check_sees_a_refused_call` may fail now and then on Linux with 'Text file busy' | Open | 2027-01-01 06:45 |  |  |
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
| 1858 | Build and release | Medium | The Mac app says it runs on macOS 11, but its C++ code (Luau) is probably compiled for the build machine's macOS 15 | Open | 2027-01-01 06:51 |  |  |
| 1859 | Build and release | Medium | An install into a new folder that stops half way is forgotten, and a later update makes a second copy | Open | 2027-01-01 06:51 |  |  |
| 1866 | Build and release | Medium | Unticking 'Open .ablecraft Sets with AbleCraft' in an update does nothing | Open | 2027-01-01 06:51 |  |  |
| 1867 | Build and release | Medium | An AppImage or Linux archive made in WSL from a Windows checkout carries a menu entry with Windows line endings. .gitattributes fixes the endings of *.sh only, so with core.autocrlf on, assets/linux/ablecraft.desktop and ablecraft-mime.xml are checked out with CRLF (they are in this folder now) | Open | 2027-01-01 06:51 |  |  |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 1307 | Build and release | Low | Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1308 | Build and release | Low | After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1785 | Build and release | Low | On Linux a changed AbleCraft icon never reaches people who already have an older one | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1825 | Build and release | Low | A licence file added to a vendored library that had none isn't built into the program until something else makes the build script run again | Open | 2027-01-01 06:45 |  |  |
| 1868 | Build and release | Low | One short network fault while fetching the packing tools fails the Linux job, and that commit then gets no release | Open | 2027-01-01 06:51 |  |  |
| 1869 | Build and release | Low | A copy that fails half way leaves a partial `ablecraft.new` in the install folder, and `--remove` doesn't take it away | Open | 2027-01-01 06:51 |  |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 1185 | CI | Low | The newest commit's release can be dropped when an older run is re-run or Build is started by hand | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1310 | CI | Low | A deleted branch's fix-list issue can come back open and stay open | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1871 | CI | Low | A compiler help text of several lines breaks the fix list's layout | Open | 2027-01-01 06:51 |  |  |
| 1530 | Files | Medium | The clip envelopes of an unwarped audio clip may run at the wrong speed | Open | 2026-12-31 08:29 |  |  |
| 1769 | Files | Medium | A Sampler with several samples from a Live Set plays transposed twice as far as in Live | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1770 | Files | Medium | Drum Rack pads from a Live Set lose the volume, pan and envelope set in each pad's Simpler, and nothing says so | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1771 | Files | Medium | Follow actions in a Live Set are dropped without a word, so Session clips that chained into each other just loop | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1772 | Files | Medium | Crossfader assignments in a Live Set are lost silently, so a track assigned to A or B is heard wherever the crossfader stands | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1773 | Files | Medium | A Live Drum Rack's return chains (a shared reverb or delay inside the rack) and the pads' sends to them vanish, with no note | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1774 | Files | Medium | Tuning on a pad that uses Live 12's Drum Sampler (the DrumCell element) is ignored, so the pad plays at the sample's own pitch | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1775 | Files | Medium | Automation that can't be carried over from a Live Set disappears without being listed | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1776 | Files | Medium | A Drum Kit's macro mappings are lost by Save Kit and Load Kit, and loading another kit leaves the old kit's mappings moving the new pads | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1777 | Files | Medium | Locate Missing Samples can keep saying a sample is missing just after the person has copied it into the folder | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1778 | Files | Medium | A big sample folder added to Places is listed only in part, and nothing says so | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1779 | Files | Medium | SFZ instruments that put a #define or #include on a line with something else load with parts missing | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1780 | Files | Medium | SFZ instruments that balance their layers with `amplitude`, `group_volume`, `master_volume` or `global_volume` play with the wrong levels | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1781 | Files | Medium | SoundFont zones that are meant to keep one pitch over several keys, or to cut each other off, load without either and without a note. craft-sf2 ignores scaleTuning and exclusiveClass, so its regions don't carry them; `load_up_to` can't tell, and this comment lists only the filter, LFOs and modulation envelope as left out | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1782 | Files | Medium | --export can refuse a Set over a sample or plug-in that isn't heard because another rack chain or drum pad is soloed | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1807 | Files | Medium | The tempo in a sample's file name is missed when a dot comes right before the number | Open | 2027-01-01 06:38 |  |  |
| 1356 | Files | Low | On Windows, opening a Set from Explorer while the program runs may leave its window behind the others | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1531 | Files | Low | Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows | Open | 2026-12-31 08:29 |  |  |
| 1747 | Files | Low | --export still refuses a Set because of samples or plug-ins on a track that Solo on another track silences | Open | 2027-01-01 06:11 |  |  |
| 1783 | Files | Low | If accepting a hand-over connection keeps failing, AbleCraft uses a whole processor core until it is closed | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1784 | Files | Low | Opening a Live Set can overstate how many samples are missing | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 08:14 |  |
| 1607 | Song model and editing | High | Splitting a MIDI clip in the middle of a held note silences the note after the cut, though the doc comment on `ArrClip::split` says both pieces 'play exactly as the whole did' | Fixed, not yet verified | 2026-12-31 20:49 | 2027-01-01 08:14 |  |
| 1737 | Song model and editing | Medium | Splitting a clip whose left edge was trimmed into a held note starts that note at the cut, though it was not heard before | Fixed, not yet verified | 2027-01-01 06:11 | 2027-01-01 08:14 |  |
| 1798 | Song model and editing | Medium | Generate > Seed can write notes of the same pitch that overlap each other, so the later note may be cut short | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1799 | Song model and editing | Medium | Generate > Stacks writes wrong chords when the Set's scale does not have seven notes | Fixed, not yet verified | 2027-01-01 06:31 | 2027-01-01 09:07 |  |
| 1803 | Song model and editing | Medium | A piece cut from an Arrangement clip plays its unlinked envelopes from the wrong place once it is pasted into a Session slot | Open | 2027-01-01 06:38 |  |  |
| 1804 | Song model and editing | Medium | A copied clip with a Send envelope can drive the wrong return when it is pasted after a return track was deleted | Open | 2027-01-01 06:38 |  |  |
| 1805 | Song model and editing | Medium | A copied track can take its sound from, or send it to, the wrong track when it is pasted after another track was inserted, moved or deleted | Open | 2027-01-01 06:38 |  |  |
| 1806 | Song model and editing | Medium | A clip with a 'Jump to N' follow action can jump to the wrong row after scenes are inserted or deleted | Open | 2027-01-01 06:38 |  |  |
| 1808 | Song model and editing | Medium | Consolidate joins only one clip when several Arrangement clips were picked with Ctrl+click | Open | 2027-01-01 06:38 |  |  |
| 1809 | Song model and editing | Medium | Paste Time can put a take's recording on the wrong take lane after a take lane was deleted | Open | 2027-01-01 06:38 |  |  |
| 1757 | Code quality | Low | The description of `publish` stands on the wrong function | Fixed, not yet verified | 2027-01-01 06:19 | 2027-01-01 08:14 |  |
| 1802 | Code quality | Low | A few comments and lines no longer match the code and can mislead the next person | Open | 2027-01-01 06:31 |  |  |
| 1811 | Code quality | Low | The demo Set's 'Chords' clip has a note outside the Set's own scale | Open | 2027-01-01 06:38 |  |  |
| 1812 | Code quality | Low | A comment says 'everything fades out over the last eight bars', but only the Pad and the Keys do | Open | 2027-01-01 06:38 |  |  |
| 1834 | Code quality | Low | The golden test's header and `docs/AUDIO-MATHS.md` no longer say what the recording is | Open | 2027-01-01 06:45 |  |  |
| 1872 | Code quality | Low | a_take_begun_while_playing_keeps_what_was_played (lines 716-730) repeats the Set-up of takes_land_where_they_were_played (lines 571-586): the rec-1506 TestDir, an empty Song at 120 BPM, app.path, driver_comp_ms/record_quant at 0, the MIDI, audio and other tracks, arming, monitor, delay_ms and the spectral_blur device | Open | 2027-01-01 06:55 |  |  |
| 1873 | Code quality | Low | The code that finds the clicks in a recorded take (quiet counter, threshold 0.02, gap of 6,000 samples, filter_map, collect) is written three times: lines 675-680, 802-807 and 908-914 | Open | 2027-01-01 06:55 |  |  |
| 1874 | Code quality | Low | answer() and answered() (lines 9-22) are copies of the two helpers in src/files_tests.rs:10-24, down to the comment. files_tests takes &Path instead of PathBuf, and its answered() also calls app.finish_edit() | Open | 2027-01-01 06:55 |  |  |
| 1875 | Code quality | Low | Making a playable plug-in from a Device (fx::create, set_param for every parameter of d, prepare(48_000.0, 480, 2)) is the same 5 lines in three new tests: src/panel_tests.rs:498-502, src/panel_tests.rs:532-536 and src/interface_tests.rs:421-425. effect_tests::device is close but is private to that file, takes a list of settings rather than a Device, and prepares for 512 frames | Open | 2027-01-01 06:55 |  |  |
| 1860 | Tools and check scripts | Medium | An export that fails can pass the Linux check | Open | 2027-01-01 06:51 |  |  |
| 1861 | Tools and check scripts | Medium | A hang counts as a pass in the check that an unwritable picture fails | Open | 2027-01-01 06:51 |  |  |
| 1862 | Tools and check scripts | Low | On Windows the MCP check can report a failure that isn't there when an answer holds certain non-English letters | Open | 2027-01-01 06:51 |  |  |
| 1863 | Tools and check scripts | Low | A click step with an extra or misspelt word doesn't stop the run, although the header says a step it doesn't know does | Open | 2027-01-01 06:51 |  |  |
| 1864 | Tools and check scripts | Low | When the Escape after a click isn't carried out, the run still ends well | Open | 2027-01-01 06:51 |  |  |
| 1865 | Tools and check scripts | Low | A check given a wrong program path leaves its temporary home behind, with the token in its config.toml | Open | 2027-01-01 06:51 |  |  |
| 1870 | Tools and check scripts | Low | mcp-check-test.py can fail now and then because two of its side-by-side checks pick the same port | Open | 2027-01-01 06:51 |  |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (14)
- [Security and network](review/security-and-network.md) (11)
- [MIDI](review/midi.md) (7)
- [Interface](review/interface.md) (45)
- [Files](review/files.md) (21)
- [Instruments and effects](review/instruments-and-effects.md) (15)
- [Song model and editing](review/song-model-and-editing.md) (10)
- [Tests and startup](review/tests-and-startup.md) (21)
- [Build and release](review/build-and-release.md) (27)
- [CI](review/ci.md) (5)
- [Tools and check scripts](review/tools-and-check-scripts.md) (7)
- [Code quality](review/code-quality.md) (9)
