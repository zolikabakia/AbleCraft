# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(124).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 1368 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 120 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 1 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 3 | Nothing to verify yet |
| Numbered findings | 1492 | 1368 fully verified (91 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #908-910. Cycle 8 medium review 2026-12-23, `0b39e885`: #967-970. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1046-1072. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1212-1227. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1324-1339. Cycle 17 medium review 2026-12-31 04:05 UTC, `4585f069`: #1420-1427. |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #911-912. Cycle 8 medium review 2026-12-23, `0b39e885`: #971-972. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1073-1086. Cycle 15 medium review 2026-12-30 18:52 UTC, `82bcaf2f`: #1228-1232. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1340-1342. Cycle 17 medium review 2026-12-31 04:04 UTC, `4585f069`: #1428-1431. |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847 Cycle 7 medium review 2026-12-23, `7bd598e7`: #913-914; #932-933 held back (#829, #847 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #973-975; #932 still present. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1087-1102. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1233-1245. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1343-1359. Cycle 17 medium review 2026-12-31 04:18 UTC, `4585f069`: #1432-1443. |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849 Cycle 7 medium review 2026-12-23, `7bd598e7`: #915-919. Cycle 8 medium review 2026-12-23, `0b39e885`: #976. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1103-1121. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1246-1253. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1360-1369. Cycle 17 medium review 2026-12-31 04:18 UTC, `4585f069`: #1444-1453. |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #920 held back (#811 again), #921-922; #850 still present. Cycle 8 medium review 2026-12-23, `0b39e885`: #981 held back (#665 again); #851's cause found (note in its section). Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1122-1138. Cycle 15 medium review 2026-12-30 19:01 UTC, `82bcaf2f`: #1254-1261. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1384-1392. Cycle 17 medium review 2026-12-31 04:26 UTC, `4585f069`: #1454-1464. |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality Cycle 7 medium review 2026-12-23, `7bd598e7`: #923-926; #934-937 held back (#855, #618/#538, #669, #815 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #977-979; #982 held back (#541 again); #937 still present. Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1139-1166. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1262-1282. Cycle 16 medium review 2026-12-31 00:40 UTC, `f6caacae`: #1370-1383. Cycle 17 medium review 2026-12-31 04:26 UTC, `4585f069`: #1465-1474. |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #927-929. Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1167-1180. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1283-1301. Cycle 16 medium review 2026-12-31 00:50 UTC, `f6caacae`: #1393-1395. Cycle 17 medium review 2026-12-31 04:31 UTC, `4585f069`: #1475-1485. |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #938 held back (#867 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #980; #938 still present. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1181-1183. Cycle 15 medium review 2026-12-30 19:16 UTC, `82bcaf2f`: #1302-1304. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1396-1397. Cycle 17 medium review 2026-12-31 04:25 UTC, `4585f069`: #1486-1487. |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important Cycle 7 medium review 2026-12-23, `7bd598e7`: #930-931; #939 held back (#100 again). Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:36 UTC, `0d6b2dbd`: #1184-1194. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1305-1310. Cycle 16 medium review 2026-12-31 00:56 UTC, `f6caacae`: #1398-1400. Cycle 17 medium review 2026-12-31 04:31 UTC, `4585f069`: nothing. |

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
move the finding to `FIXED.md`. On 2026-12-31 the list holds 11 High, 62 Medium and 51 Low findings
and 0 Info: 82 open, 2 fixed in part and 40 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

The fixes no test can show (they need hardware, a Mac, the installer, a GitHub event or the person's
go-ahead) have a try-out each in [`docs/TRY-OUTS.md`](docs/TRY-OUTS.md); keep it in step too.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1422 | Audio engine | High | On a card opened as 24-bit (the formats added for #1335), a sample at +1.0 is sent out as full negative scale, a loud crack | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1423 | Audio engine | High | Freeze or Bounce Track in Place turns a deactivated session clip into silence, and Bounce then replaces the original with it | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 1052 | Audio engine | Medium | Sound card input never comes back after its device is unplugged | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 16:56 |  |
| 1334 | Audio engine | Medium | On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1335 | Audio engine | Medium | On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1420 | Audio engine | Medium | The follow action "Any" is not random: with 2, 4, 5, 8 or 10 clips on a track it picks the clip that is already playing, every time | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1421 | Audio engine | Medium | A note still hangs when the key zone of a MIDI effect rack's chain is edited while the key is held, so the fix for #1065 does not work in the app | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1424 | Audio engine | Medium | Freezing or bouncing a session clip that doesn't loop cuts it off when its End marker lies past its loop end | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1425 | Audio engine | Medium | A hosted instrument inside a rack keeps its note sounding for good when the rack is switched off while the note is held | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1426 | Audio engine | Medium | In a 5.1 Set, a track that takes its sound from Main or Resampling gets nothing from tracks with a Surround Panner | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1427 | Audio engine | Medium | A group's exported stem plays the tracks inside it that are muted in the Set | Fixed, not yet verified | 2026-12-31 04:05 | 2026-12-31 04:49 |  |
| 1416 | Audio engine | Low | In a 5.1 Set, Bounce to New Track and Paste Bounced Audio put the clip on a track without the Surround Panner, so it comes from the front pair | Fixed, not yet verified | 2026-12-31 03:53 | 2026-12-31 04:49 |  |
| 1428 | Security and network | High | A script can crash AbleCraft, and unsaved work is lost | Fixed, not yet verified | 2026-12-31 04:04 | 2026-12-31 05:03 |  |
| 1429 | Security and network | Medium | An assistant's `select` with only a scene doesn't really pick the scene | Fixed, not yet verified | 2026-12-31 04:04 | 2026-12-31 05:03 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 1430 | Security and network | Low | The `launch` tool's "clip" action says "Launched ..." when nothing starts, or when the clip stops | Fixed, not yet verified | 2026-12-31 04:04 | 2026-12-31 05:03 |  |
| 1431 | Security and network | Low | One message with a huge JSON-RPC batch can freeze the window and use a lot of memory | Fixed, not yet verified | 2026-12-31 04:04 | 2026-12-31 05:03 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 1467 | Interface | High | Freezing or bouncing in place a MIDI track whose Monitor is In makes it play the sound card's input | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 04:49 |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-24 02:51 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 1085 | Interface | Medium | Keyboard shortcuts used in a plug-in's window also play notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1379 | Interface | Medium | An Arrangement clip whose loop or start marker is not at 0 is drawn with other notes or audio than it plays | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 04:49 |  |
| 1465 | Interface | Medium | A MIDI clip with Loop off and a Start marker past 0 goes silent before its end after its right edge is dragged in the Arrangement | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 04:49 |  |
| 1466 | Interface | Medium | Notes recorded over a non-looping Arrangement clip past its End marker are stored but never heard | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 04:49 |  |
| 1468 | Interface | Medium | With EXT sync on, a MIDI Continue starts from the insert marker instead of where playback stopped | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:50 |  |
| 1469 | Interface | Medium | A key or MIDI mapping to a device's control or on/off switch stops working once the device is grouped into a rack | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:50 |  |
| 1470 | Interface | Medium | Capture MIDI spaces the notes wrongly when they were played along with a tempo lane that differs from the Set's tempo | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:50 |  |
| 1471 | Interface | Medium | Changes made to a Surround Panner while its track is frozen are lost without a word at Unfreeze | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 04:49 |  |
| 1474 | Interface | Medium | A plain click on one of several Ctrl+clicked Arrangement clips doesn't pick that clip alone, although the comment at line 767 says it does | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:50 |  |
| 1475 | Interface | Medium | Adding an instrument to a rack chain that already holds devices puts it last: an instrument already there goes silent, and effects already there stop doing anything | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1476 | Interface | Medium | With a rack's Auto Select on, you can't open another chain by hand: the list jumps back to the chain that last played | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1477 | Interface | Medium | Just looking around in a drum kit or rack counts as an edit: it adds undo steps, clears Redo and marks the Set as changed | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1478 | Interface | Medium | Long messages in the pop-up at the bottom right can't be read to the end: the text runs out of its box and off the window | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1479 | Interface | Medium | In the light themes, what a script prints is almost invisible in the Script window | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1481 | Interface | Medium | Moving through the browser list with the Up and Down keys loses the selected row: the list doesn't scroll along | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1483 | Interface | Medium | Humanize can silence notes at the edges of a clip | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:14 |  |
| 1484 | Interface | Medium | With Loop off, a clip's Start can be put after its End, and it can't be put in the part past the loop length | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 04:49 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 1045 | Interface | Low | Feature: a Script window where the person and the AI write and run the same scripts | Fixed, not yet verified | 2026-12-28 20:38 | 2026-12-29 20:00 |  |
| 1414 | Interface | Low | Export Audio's Length row counts every bar as long as the Set's first one and every second at the Set's own tempo, ignoring time signature changes and the tempo lane | Fixed, not yet verified | 2026-12-31 03:53 | 2026-12-31 05:50 |  |
| 1415 | Interface | Low | The track status display counts a one-shot session clip's time left at the Set's own tempo, not the tempo it plays at (the tempo lane or a scene's tempo under way) | Fixed, not yet verified | 2026-12-31 03:53 | 2026-12-31 05:50 |  |
| 1419 | Interface | Low | Reset to Defaults on a hosted plug-in with a saved default puts back only the controls it shows, not the patch the default holds since #1353, and says 'already there' when only the patch differs | Fixed, not yet verified | 2026-12-31 03:53 | 2026-12-31 05:50 |  |
| 1472 | Interface | Low | Paste Bounced Audio pastes silence when a MIDI clip's track was frozen after the clip was copied | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 04:49 |  |
| 1473 | Interface | Low | A locator set during a count-in at the song's start lands before beat 0, where it can't be seen or reached | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:50 |  |
| 1480 | Interface | Low | In the light themes, the warning that a rack's plug-in is missing can hardly be read | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1482 | Interface | Low | Pressing the crossfader's handle moves it towards B at once | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 1485 | Interface | Low | Some Drum Bus controls can't be mapped to a MIDI controller or a key: Trim, Output and Dry/Wet, the Drive Type buttons and Comp | Fixed, not yet verified | 2026-12-31 04:31 | 2026-12-31 05:50 |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 1446 | Instruments and effects | Medium | Grain Stream's Grain Random control does next to nothing | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1447 | Instruments and effects | Medium | Pitch Correct makes low voices warble at high sample rates | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1448 | Instruments and effects | Medium | Synced devices set to 1 Bar or 2 Bars drift against the bar in any time signature but 4/4 | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1449 | Instruments and effects | Medium | With dense grains, notes already sounding jump in level whenever another note starts or ends | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1452 | Instruments and effects | Medium | Notes played while Cycle Blend's sample is still being analysed are lost, even if they are still held when it is ready | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1444 | Instruments and effects | Low | Stutter Repeat skips a whole Interval when sound comes back just after its line following a silence | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1450 | Instruments and effects | Low | With all 32 Drum Sampler Kit voices sounding, a new hit can cut off one that has only just started, while older tails ring on | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1451 | Instruments and effects | Low | The Drum Sampler Kit ignores All Sound Off (CC 120) and All Notes Off (CC 123) | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1453 | Instruments and effects | Low | Multi Drive's Rectify shape makes a thump whenever the effect starts, even with nothing coming in | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:25 |  |
| 1486 | Tests and startup | Medium | The stress test reports "No problems" for an export full of NaN or infinite samples, or one whose device crashed | Fixed, not yet verified | 2026-12-31 04:25 | 2026-12-31 05:56 |  |
| 1487 | Tests and startup | Medium | `ablecraft --export` says "exported ..." and ends with code 0 when a device crashed during the render and its part is missing from the file | Fixed, not yet verified | 2026-12-31 04:25 | 2026-12-31 05:56 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed in part | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 1418 | Tests and startup | Low | The two tests of #1368 say they show the Speaker Cabinet's Far microphone losing its bounce at 96 kHz, but both pass with its tail_samples taken out: the filters ring past the bounce, so the effect was never rested early for any sound one can hear | Fixed, not yet verified | 2026-12-31 03:53 | 2026-12-31 05:56 |  |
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
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 1307 | Build and release | Low | Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1308 | Build and release | Low | After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 1185 | CI | Low | The newest commit's release can be dropped when an older run is re-run or Build is started by hand | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1310 | CI | Low | A deleted branch's fix-list issue can come back open and stay open | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1432 | Files | High | A warped clip from a Live Set drifts out of time after its last user-placed warp marker | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1433 | Files | Medium | A clip envelope drawn as one flat line in a Live Set is lost, so the clip plays at full level | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1434 | Files | Medium | A Simpler (or a Sampler with one sample) from a Live Set plays the whole sample at the wrong pitch when it was cropped, looped or transposed | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1435 | Files | Medium | A sample from a library that moved can be replaced by another file of the same name | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:08 |  |
| 1436 | Files | Medium | Layered pads of a Live drum rack put their second sample on an unrelated pad | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1437 | Files | Medium | Scenes from a Live Set lose their own tempo and time signature without a word | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1438 | Files | Medium | Time signature changes along a Live Set's arrangement are dropped, so every bar after the first change is drawn and counted wrongly | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1439 | Files | Medium | A tempo-synced Delay from a Live Set opens with AbleCraft's default note lengths instead of its own | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:03 |  |
| 1443 | Files | Medium | Separate Stems freezes the window while it works on a long recording | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:08 |  |
| 1356 | Files | Low | On Windows, opening a Set from Explorer while the program runs may leave its window behind the others | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1440 | Files | Low | On Linux, an SFZ made on Windows can load silent or be refused when the letter case of its sample paths differs from the files | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:08 |  |
| 1441 | Files | Low | Convert Drums to MIDI makes notes of one drum that overlap when hits come quickly | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:08 |  |
| 1442 | Files | Low | Loading an ordinary SoundFont that has more than one preset says its samples weren't found, although every one loaded | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:08 |  |
| 1417 | Code quality | Low | The doc comment of with_errors now stands above MIDI_LIMIT: MIDI_LIMIT and with_frozen (#1390, #1391) were put between the comment and its function | Fixed, not yet verified | 2026-12-31 03:53 | 2026-12-31 05:59 |  |
| 1488 | Code quality | Low | The steps 'draw the view twice, look a widget up by its id, take its centre, click it' are written out in six new places: picks_tests.rs:105-108, 276-280, 302-305 and 311-314, limits_tests.rs:37-40, and app.rs:12990-12993. testui::Harness has click_label for labels but nothing for ids | Fixed, not yet verified | 2026-12-31 04:36 | 2026-12-31 05:59 |  |
| 1489 | Code quality | Low | The closure `menu` in a_rendered_track_lets_go_of_its_takes (515-526) repeats click_track_menu (app.rs:14789-14798): the same 400x1200 Harness, track_menu view, two frames, click_label with the same message, and run of app.later | Fixed, not yet verified | 2026-12-31 04:36 | 2026-12-31 05:59 |  |
| 1490 | Code quality | Low | Two new tests build by hand the '120 BPM Set with one duo_synth MIDI track' that cycle14_tests::set(1) (engine.rs:11460) already makes: a_note_from_before_the_loop_sounds_on_every_pass (843-848) and a_chased_note_keeps_its_chance_and_velocity (887-891) | Fixed, not yet verified | 2026-12-31 04:36 | 2026-12-31 05:59 |  |
| 1491 | Code quality | Low | The new part_at (40-48) is another hand-written measurement of one frequency without a window | Fixed, not yet verified | 2026-12-31 04:36 | 2026-12-31 05:59 |  |
| 1492 | Code quality | Low | The doc comment 'A middle-button drag never reaches the widgets ... and the pan sees how far the pointer went while it was down' (914-915) stands on the helper ev() (916), which only wraps an event in a RawInput | Fixed, not yet verified | 2026-12-31 04:36 | 2026-12-31 05:59 |  |
| 1445 | Song model and editing | Medium | The Quantize note tool can silence notes near the end of a clip | Fixed, not yet verified | 2026-12-31 04:18 | 2026-12-31 05:14 |  |
| 1454 | Song model and editing | Medium | A Groove Pool groove can silence a clip's last or first note on every loop pass | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:14 |  |
| 1455 | Song model and editing | Medium | Consolidate draws wrong clip envelopes for loops whose length isn't exact in binary, such as triplet lengths | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1456 | Song model and editing | Medium | Slice to New MIDI Track can leave silence at the start of play and on every loop pass | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1457 | Song model and editing | Medium | Paste Time puts MIDI clips on an audio track when the range was copied before the track was frozen and then flattened | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1458 | Song model and editing | Medium | Paste Time can automate the wrong return's send | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1464 | Song model and editing | Medium | A damaged Set with more than 128 pads in a drum kit can crash AbleCraft from the Chain Mixer | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1459 | Song model and editing | Low | Paste Time makes automation lanes for devices that are no longer on the track | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1460 | Song model and editing | Low | A damaged Set file can hold locators, time signature changes and automation points at any finite beat | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1461 | Song model and editing | Low | Grouping tracks leaves the numbered names after it out of step, and a later insert can give two tracks the same name | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1462 | Song model and editing | Low | Duplicate Loop can change how the clip sounds when a note is longer than what is left of the loop | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |
| 1463 | Song model and editing | Low | The Set written by `ablecraft --make-demo` opens without its drum loop unless AbleCraft is started from the same folder | Fixed, not yet verified | 2026-12-31 04:26 | 2026-12-31 05:35 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (14)
- [Security and network](review/security-and-network.md) (5)
- [MIDI](review/midi.md) (4)
- [Interface](review/interface.md) (32)
- [Files](review/files.md) (13)
- [Instruments and effects](review/instruments-and-effects.md) (10)
- [Song model and editing](review/song-model-and-editing.md) (12)
- [Tests and startup](review/tests-and-startup.md) (5)
- [Build and release](review/build-and-release.md) (19)
- [CI](review/ci.md) (4)
- [Tools and check scripts](review/tools-and-check-scripts.md) (0)
- [Code quality](review/code-quality.md) (6)
