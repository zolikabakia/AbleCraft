# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(136).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 1277 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 132 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 1 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 3 | Nothing to verify yet |
| Numbered findings | 1413 | 1277 fully verified (90 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #908-910. Cycle 8 medium review 2026-12-23, `0b39e885`: #967-970. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1046-1072. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1212-1227. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1324-1339. |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #911-912. Cycle 8 medium review 2026-12-23, `0b39e885`: #971-972. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1073-1086. Cycle 15 medium review 2026-12-30 18:52 UTC, `82bcaf2f`: #1228-1232. Cycle 16 medium review 2026-12-31 00:23 UTC, `f6caacae`: #1340-1342. |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847 Cycle 7 medium review 2026-12-23, `7bd598e7`: #913-914; #932-933 held back (#829, #847 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #973-975; #932 still present. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1087-1102. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1233-1245. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1343-1359. |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849 Cycle 7 medium review 2026-12-23, `7bd598e7`: #915-919. Cycle 8 medium review 2026-12-23, `0b39e885`: #976. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1103-1121. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1246-1253. Cycle 16 medium review 2026-12-31 00:34 UTC, `f6caacae`: #1360-1369. |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #920 held back (#811 again), #921-922; #850 still present. Cycle 8 medium review 2026-12-23, `0b39e885`: #981 held back (#665 again); #851's cause found (note in its section). Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1122-1138. Cycle 15 medium review 2026-12-30 19:01 UTC, `82bcaf2f`: #1254-1261. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1384-1392. |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality Cycle 7 medium review 2026-12-23, `7bd598e7`: #923-926; #934-937 held back (#855, #618/#538, #669, #815 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #977-979; #982 held back (#541 again); #937 still present. Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1139-1166. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1262-1282. Cycle 16 medium review 2026-12-31 00:40 UTC, `f6caacae`: #1370-1383. |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #927-929. Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1167-1180. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1283-1301. Cycle 16 medium review 2026-12-31 00:50 UTC, `f6caacae`: #1393-1395. |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #938 held back (#867 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #980; #938 still present. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1181-1183. Cycle 15 medium review 2026-12-30 19:16 UTC, `82bcaf2f`: #1302-1304. Cycle 16 medium review 2026-12-31 00:46 UTC, `f6caacae`: #1396-1397. |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important Cycle 7 medium review 2026-12-23, `7bd598e7`: #930-931; #939 held back (#100 again). Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:36 UTC, `0d6b2dbd`: #1184-1194. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1305-1310. Cycle 16 medium review 2026-12-31 00:56 UTC, `f6caacae`: #1398-1400. |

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
move the finding to `FIXED.md`. On 2026-12-31 the list holds 12 High, 71 Medium and 53 Low findings
and 0 Info: 96 open, 1 fixed in part and 39 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

The fixes no test can show (they need hardware, a Mac, the installer, a GitHub event or the person's
go-ahead) have a try-out each in [`docs/TRY-OUTS.md`](docs/TRY-OUTS.md); keep it in step too.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1324 | Audio engine | High | Exporting stems while any return is soloed gives silent files | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:25 |  |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 1052 | Audio engine | Medium | Sound card input never comes back after its device is unplugged | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 16:56 |  |
| 1325 | Audio engine | Medium | Every render, and every newly loaded device, still starts devices on craft-libs effects at their default settings and glides to the Set's values (#968 again) | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1326 | Audio engine | Medium | After the playhead is moved while playing, clips launched with 1 Beat, 1/2 or finer quantization start off the beat | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1327 | Audio engine | Medium | Giving a clip that has been playing for a while a follow action, or switching Follow Actions on, makes the track race through its clips, and a one-shot clip in the chain silences it | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1328 | Audio engine | Medium | MPE Control does nothing for the instruments that take per-note expression, which are the ones it is meant for | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1329 | Audio engine | Medium | A device control moved by a session clip's envelope stays where the envelope left it after the clip stops, then jumps back at the next unrelated edit | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1330 | Audio engine | Medium | Playing a hardware synth through a track sends only the notes: the keyboard's pitch bend, mod wheel, sustain pedal and pressure never reach it | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1331 | Audio engine | Medium | With Chase MIDI Notes on, a long note that began before the arrangement loop is heard on the first pass only | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1334 | Audio engine | Medium | On Linux, a stereo input can be recorded as mono when the input's default rate differs from the output's | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1335 | Audio engine | Medium | On Linux, a sound card whose best format is 24-bit gives no sound at all, and can't be recorded from. cpal's ALSA default ranks I24 above I16, but `open` and `start_input` (line 7312) have no arm for it and return an error without trying another format | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1337 | Audio engine | Medium | In a 5.1 Set, freezing, bouncing or consolidating a track with a Surround Panner bakes its place in the room into a stereo file | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:25 |  |
| 1332 | Audio engine | Low | Starting or jumping into the middle of a note with a Chance below 100 % always plays it, even at 0 % | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1333 | Audio engine | Low | Hardware that follows AbleCraft's MIDI clock is never told to stop when the output comes back at another sample rate during playback | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1336 | Audio engine | Low | Unticking a port's Sync box, or switching the audio engine off, while playing leaves the hardware on that port without a MIDI Stop | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1338 | Audio engine | Low | A count-in from the Set's start clicks every beat with the weak sound, so its bar's first beat isn't marked | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:04 |  |
| 1339 | Audio engine | Low | Switching Channel EQ's Low Cut on or off can click | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:48 |  |
| 1340 | Security and network | Medium | An assistant's open_set that fails still ends the recording the person is making. mcp_one_call calls finish_recording() as soon as the tool is named new_set, load_demo or open_set, before the server has checked that the file exists or can be read | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:04 |  |
| 1341 | Security and network | Medium | After a time signature change, every MCP bar number is wrong: assistants place clips, move the playhead and read positions at other bars than the ruler shows. apply_transport and live_state (lines 1261-1265), and in src/mcp.rs info (335, 349-352), add_clip (510-528) and set_clip_notes (752), all use the first signature's bar_len() and ignore sig_changes | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:04 |  |
| 1342 | Security and network | Medium | set_info tells an assistant that a Set in any scale other than Minor is "major". info() writes minor for scale index 1 and major for everything else, but SCALES also has Dorian, Phrygian, Harmonic Minor, the pentatonics and more | Fixed, not yet verified | 2026-12-31 00:23 | 2026-12-31 01:04 |  |
| 1388 | Security and network | Medium | A damaged or hostile Set file can send huge pitch bends to per-note instruments | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 1389 | Security and network | Medium | `sanitize` never checks the Min and Max of key and MIDI mappings, so a Set file can put NaN into a track's volume, pan or send | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 1390 | Security and network | Medium | Importing a huge file named .mid reads all of it into memory on the window's thread before anything checks it | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 1370 | Interface | High | MIDI notes played during the count-in are recorded into the song, although recording should only start at the marker (audio takes skip the count-in) | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:04 |  |
| 1371 | Interface | High | Ctrl+X can silently delete notes that are not on screen instead of cutting the picked clip | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1394 | Interface | High | Settings > Audio > Turn audio off closes the engine directly, without finishing a running recording, stopping playback or releasing MIDI notes | Fixed, not yet verified | 2026-12-31 00:50 | 2026-12-31 01:25 |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-24 02:51 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 1085 | Interface | Medium | Keyboard shortcuts used in a plug-in's window also play notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1320 | Interface | Medium | After a time signature change the control bar's song position and loop start fields count every bar as long as the first one, so they show and set other bars than the ruler | Fixed, not yet verified | 2026-12-31 00:14 | 2026-12-31 01:04 |  |
| 1372 | Interface | Medium | "Duplicate" in a note's right-click menu duplicates the whole clip, not the picked notes | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1373 | Interface | Medium | An Arrangement clip pasted into a Session slot loses its cut: it plays from the clip's beginning and at its full length | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1374 | Interface | Medium | After Bounce Track in Place on a MIDI track with take lanes, clicking a take lane can silence part of the track | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1375 | Interface | Medium | A track the person named themselves can be renamed when something is dropped on it | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1376 | Interface | Medium | The count-in has the wrong length and accents when the marker is after a time signature change | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:04 |  |
| 1377 | Interface | Medium | Capture MIDI can put a phrase off the downbeat in a Set with a time signature change | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:04 |  |
| 1378 | Interface | Medium | The Arrangement's time ruler shows wrong minutes and seconds in a Set with tempo automation | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:04 |  |
| 1379 | Interface | Medium | An Arrangement clip whose loop or start marker is not at 0 is drawn with other notes or audio than it plays | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:04 |  |
| 1380 | Interface | Medium | A clip envelope on a device inside a rack cannot be shown, edited or cleared by itself | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1383 | Interface | Medium | Some clip commands change an Arrangement clip that is not on screen while the Session View shows | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 1393 | Interface | Medium | Dragging a whole velocity zone against the left edge of the rack's zone editor makes it narrower on every frame until it collapses | Fixed, not yet verified | 2026-12-31 00:50 | 2026-12-31 01:25 |  |
| 1395 | Interface | Medium | Stretch x2 or /2 on selected notes moves them to another place in the clip instead of stretching them where they are | Fixed, not yet verified | 2026-12-31 00:50 | 2026-12-31 01:25 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 1045 | Interface | Low | Feature: a Script window where the person and the AI write and run the same scripts | Fixed, not yet verified | 2026-12-28 20:38 | 2026-12-29 20:00 |  |
| 1323 | Interface | Low | No test covers the rule that keeps bar lines and steps "no nearer than a sixteenth" in GridLines::apart | Fixed, not yet verified | 2026-12-31 00:14 | 2026-12-31 01:04 |  |
| 1357 | Interface | Low | Showing a frozen track copies all its devices every frame | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 01:48 |  |
| 1381 | Interface | Low | The track status display shows a wrong pass count and pie for a looping clip whose loop or start marker is not at 0 | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:04 |  |
| 1382 | Interface | Low | A mapped knob or fader that sends the value already set still makes an empty Undo step and clears Redo | Fixed, not yet verified | 2026-12-31 00:40 | 2026-12-31 01:25 |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 1343 | Instruments and effects | Medium | A warped zone loses its attack: the first thing heard is the sample 30 ms in | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1360 | Instruments and effects | Medium | The Pedal's Overdrive type breaks up into thin, octave-up spikes on loud sounds at high Gain | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1361 | Instruments and effects | Medium | A Duo Synth Shaped engine loses its fundamental and jumps an octave up while Shape moves from saw to square | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1362 | Instruments and effects | Medium | Freeze on the Tempo Echo and the Dual Reverb dulls and fades the held sound, although the reverb's help says it "holds the tail forever" | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1364 | Instruments and effects | Medium | Stutter Repeat does nothing audible when Gate is no longer than Grid | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1365 | Instruments and effects | Medium | Notes can keep sounding after a controller sends Reset All Controllers with the sustain pedal down | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1366 | Instruments and effects | Medium | Cycle Blend goes silent when the chosen sample has no usable cycles, even though the other sample would play | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1367 | Instruments and effects | Medium | Turning or automating Decay, Predelay or the cuts on the Convolution Reverb clicks while it is ringing | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1368 | Instruments and effects | Medium | The Auto Filter's Comb type can lose its ringing after a short hit, and play it later under the next sound | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1363 | Instruments and effects | Low | The Dual Reverb leans to the left and smears when Predelay is long | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:14 |  |
| 1396 | Tests and startup | Medium | `--export` of a Set whose samples can't be found writes a file with those tracks silent, says "exported ..." and ends with exit code 0 | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 02:43 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed in part | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 1321 | Tests and startup | Low | The test note_copy_drag_tests::a_copy_drag_back_to_its_start_leaves_no_copies failed once in the whole suite with a Linux build running beside it, and could not be made to fail again (two more whole runs, 40 runs alone, 480 runs 40 at a time) | Fixed, not yet verified | 2026-12-31 00:14 | 2026-12-31 02:43 |  |
| 1397 | Tests and startup | Low | Several Sets named on the command line: all but the first are dropped without a word when the program starts beside another copy (`--arrangement`, `--control`) or with `ABLECRAFT_MULTI` set | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 02:43 |  |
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
| 1400 | Build and release | Medium | The Linux packages can carry a version that the program inside doesn't have | Fixed, not yet verified | 2026-12-31 00:56 | 2026-12-31 02:43 |  |
| 563 | Build and release | Low | The installers call a move between a release and its pre-release an update the wrong way round | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 567 | Build and release | Low | A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' | Fixed, not yet verified | 2026-12-09 08:07 | 2026-12-09 17:45 |  |
| 692 | Build and release | Low | Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:03 |  |
| 1307 | Build and release | Low | Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1308 | Build and release | Low | After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1322 | CI | High | The test a_kept_build_spares_vendor_and_never_ablecraft fails on every GitHub test job | Fixed, not yet verified | 2026-12-31 00:14 | 2026-12-31 00:14 |  |
| 1306 | CI | Medium | The Rust cache holds nothing, so every CI job compiles all dependencies from scratch | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 23:43 |  |
| 1399 | CI | Medium | A kept build can be reused on a runner image with a different compiler or SDK, although the header says the system image is in the cache's name | Fixed, not yet verified | 2026-12-31 00:56 | 2026-12-31 02:43 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 1185 | CI | Low | The newest commit's release can be dropped when an older run is re-run or Build is started by hand | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1310 | CI | Low | A deleted branch's fix-list issue can come back open and stay open | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1349 | Files | High | Autosave can be off for a whole run without the user knowing | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 01:25 |  |
| 1344 | Files | Medium | Key splits and velocity layers of a Live instrument rack are lost: every chain plays on every key | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1345 | Files | Medium | A Live rack preset (.adg) may load as an empty rack without a word | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1346 | Files | Medium | A pad of an imported Live drum rack can get the wrong file as its sample | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1347 | Files | Medium | A Sampler with many samples opens from a Live Set as one sample stretched over the whole keyboard, and nothing says so | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1348 | Files | Medium | A Live drum rack's pad levels are lost: a pad's own chain volume, pan, mute and solo aren't read | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1350 | Files | Medium | Stem separation puts half of a wide, steady sound into Drums | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1353 | Files | Medium | "Save as Default Preset" on a hosted plug-in can't work on Windows | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1358 | Files | Medium | A Live single-device preset (.adv) may never load | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1351 | Files | Low | Convert Melody or Harmony writes the wrong pitches for a clip in Repitch warp mode | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1352 | Files | Low | Many Scala tuning files are refused as not being text | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1354 | Files | Low | An older device preset whose sample is on a network path loses that path for good | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1355 | Files | Low | Some SFZ instruments sound a pedal noise on every key | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1356 | Files | Low | On Windows, opening a Set from Explorer while the program runs may leave its window behind the others | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1359 | Files | Low | A sample chosen in a Load dialog can land in another Set's device | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 02:28 |  |
| 1369 | Song model and editing | Medium | Chop repeats a note's whole pitch bend, slide or pressure curve in every part instead of cutting it up | Fixed, not yet verified | 2026-12-31 00:34 | 2026-12-31 01:56 |  |
| 1384 | Song model and editing | Medium | Cutting an Arrangement clip less than a sixteenth of a beat from its edge leaves two clips playing over each other | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 1386 | Song model and editing | Medium | A MIDI track sent to an external port whose name has a hyphen can also play into one of the Set's own tracks | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 1387 | Song model and editing | Medium | Splitting a note exactly on a step in its expression gives the right half the wrong curve | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 1391 | Song model and editing | Medium | Consolidate Time to New Scene leaves frozen tracks out of the new scene without saying so | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:56 |  |
| 1385 | Song model and editing | Low | The 'larger quantization' command makes the launch quantization smaller when it is at 8 Bars, and it can never reach 8 Bars | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:25 |  |
| 1392 | Song model and editing | Low | Pressing Ctrl+L again on a time or clip that is already looped adds an empty undo step and clears Redo | Fixed, not yet verified | 2026-12-31 00:46 | 2026-12-31 01:25 |  |
| 1398 | Tools and check scripts | Medium | When a GitHub build fails on a compile error, the "Errors" annotation leaves out the error itself and its file and line | Fixed, not yet verified | 2026-12-31 00:56 | 2026-12-31 02:43 |  |
| 1401 | Code quality | Low | The doc comment on port() describes the struct Out below it | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1402 | Code quality | Low | In tidy_track, the new loop over a zone's gain, tune, pan and track (3605-3611) writes out the body of held32 (3509-3515), which is in scope and is used a few lines below for pad_mix and the chains (3622-3632) | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 01:56 |  |
| 1403 | Code quality | Low | The new volume_norm (825) and pan_norm (830) give names to formulas that are still written out elsewhere | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1404 | Code quality | Low | keep_leaving_patches adds another hand-written read-only walk through rack chains and kit returns (5033-5042) | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 01:48 |  |
| 1405 | Code quality | Low | The Auto Pan display works out the bar length at the playhead from sig_at (733 and 735: `num as f64 * 4.0 / den.max(1) as f64`), although Song::bar_info (model.rs:3361) already returns the length of the bar a beat falls in, with the same 1e-9 tolerance at a signature change | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1406 | Code quality | Low | The lowest and highest pitch of the picked notes is folded by the same expression in three places: clippanel.rs:867 (new, Pitch box), detail.rs:2579 (new, note drag) and detail.rs:2759 (arrow keys): `fold((127, 0), /(l, h), n/ (l.min(n.pitch as i32), h.max(n.pitch as i32)))` | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1407 | Code quality | Low | The new test dropping_several_files_keeps_them_all declares `struct Dropped(PathBuf)` with its egui::DroppedFile impl (13446-13456), line for line the one inside a_dropped_set_asks_before_it_opens (12520-12530) | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1408 | Code quality | Low | overflow_tests gained the helpers shown() (940-956) and reach() (963-972), but the older test in the same module still writes both out. a_twelve_chain_rack_lets_the_last_chain_and_device_be_picked builds and draws the same rack on an Audio track in a 1600x300 harness (894-911) and has two click-the-arrow-until-drawn loops. an_extracted_chain_stays_off_or_soloed (new, 862-872) and the new Auto Pan test in devview.rs (794-802) repeat the same 'devices on the track, select it, Devices panel, harness, two frames' set-up | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1409 | Code quality | Low | clip() (32-36) and set() (39-51) repeat clip() and set() of engine.rs's cycle14_tests (11207-11211 and 11214-11225): the same note literal, and the same 120 BPM Set with n duo_synth MIDI tracks | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1410 | Code quality | Low | The latest run wrote the primary-button event by hand 7 more times: ride.rs:266, arrange.rs:3909 and 4023, clippanel.rs:1524 and 1652, rackview.rs:1015 and 1048 | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 01:04 |  |
| 1411 | Code quality | Low | Three clip panel tests write out the same way of showing an Arrangement clip in a 1500x1400 harness: 1507-1515 (new, #1255), 1642-1650 (new, #1293) and 1684-1692 (new, #1299): finish_edit, sel.set_clip(Arr(t, i)), detail = Clip, show_detail = true, Harness::new(1500.0, 1400.0), then the detail view drawn | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1412 | Code quality | Low | Two tests append a smpl chunk to a WAV file and correct its RIFF length with the same lines: 795 and 802-807 (a_wavs_own_loop_is_played) and 859 and 862-867 (new, a_samples_own_root_and_the_key_tracking_are_heard) | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |
| 1413 | Code quality | Low | One line looks up `crate::fx::info("stereo_utility").unwrap().params[0]` four times to choose the control's other end, after line 265 has looked it up already | Fixed, not yet verified | 2026-12-31 00:54 | 2026-12-31 02:46 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (19)
- [Security and network](review/security-and-network.md) (7)
- [MIDI](review/midi.md) (4)
- [Interface](review/interface.md) (27)
- [Files](review/files.md) (15)
- [Instruments and effects](review/instruments-and-effects.md) (11)
- [Song model and editing](review/song-model-and-editing.md) (7)
- [Tests and startup](review/tests-and-startup.md) (5)
- [Build and release](review/build-and-release.md) (20)
- [CI](review/ci.md) (7)
- [Tools and check scripts](review/tools-and-check-scripts.md) (1)
- [Code quality](review/code-quality.md) (13)
