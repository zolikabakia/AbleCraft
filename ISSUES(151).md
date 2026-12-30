# AbleCraft: issues

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Every finding is in one of two lists:

- **This file (`ISSUES(151).md`) and `review/`:** every finding not yet shown to be solved: open,
  fixed in part, or fixed and not yet verified. This file has the rules and the Work list, one
  row per finding; each finding's full write-up is in its category's file under `review/`.
- **[`FIXED.md`](FIXED.md):** every finding that is fixed and verified, with how it was verified.
  Nothing else goes there.

The number in this file's name is how many findings it holds (open, fixed in part, and fixed
but not yet verified, as counted below): the file is renamed (`git mv`) whenever that number
changes, and the links to it in `FIXED.md` and `review/` are updated with it.

|  | Count | Verified? |
|---|---|---|
| Fixed and verified (in `FIXED.md`) | 1168 | Yes, every one: by a test (in nearly every case one checked to fail without its fix), a check script or a try-out, as its row says |
| Fixed, not yet verified (here) | 147 | Not yet: each needs a test, a CI run or a try-out |
| Fixed in part (here) | 1 | The fixed half isn't verified on its own; the rest isn't fixed yet |
| Open, not fixed (here) | 3 | Nothing to verify yet |
| Numbered findings | 1319 | 1168 fully verified (88 %) |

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
| 1 | Audio engine | `engine`, `par`, `oversample`, `dsp_common`, `fft` | ~8,600 | 2026-12-03 13:10 UTC, `98281ca` | #17–25; #1, #5 still present. Second pass 2026-12-04 05:05 UTC, `3c2e5d3`: #203–217; #1, #5, #17–25 still present. Medium review of the changes since `b0988b6`, 2026-12-09 06:57 UTC, `390eb8a`: #483–490; #18 fixed only in part. Second medium review of the files as they stand, 2026-12-09, `4b9411e`: #569–576; #20 fixed only in part, #213 back as #569. Medium review of the #569–576 fixes, 2026-12-11 04:59 UTC, `b66a0fa`: #577–581 (#569, #572 and #573's fixes incomplete). Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #583–587 (#580's and #578's fixes incomplete). Medium review of the files as they stand, 2026-12-12 13:00 UTC, `3abf28f`: #592–600 (#572/#586 back as #592; #20's, #571's and #208's fixes don't reach #593, #594 and #599) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #641–646 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #701-707. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #735, #736; #706 found again (held back). Cycle 3 medium review, 2026-12-21 03:35 UTC (`bcb24c04`): #761–765; #765 came in with #756's fix (held back); part 2: #766–769, and #737 found again (held back); part 3: #770–773, #772 is #126 again (held back); part 4: #774–776; part 5: #777–781, #778 is #750 again (held back), #752 found again (held back); part 6a: #782–787; part 6b: #788–791, #788 came in with #727's fix (held back), #727 back to fixed in part (held back); part 7: nothing important; part 8: #792 |; Cycle 4 medium review, 2026-12-22 10:00 UTC (`289e3b8e`): #801–802; Cycle 5 medium review, 2026-12-22 13:25 UTC (`8b5b37d3`): #822–824, #822 is #18 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #843–845, #843 came in with #824's fix (held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #908-910. Cycle 8 medium review 2026-12-23, `0b39e885`: #967-970. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1046-1072. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1212-1227. |
| 2 | Network, MCP, MIDI | `netsync`, `mcp`, `mcp_live`, `midi_in`, `midi_out`, `midifile`, `mpe`, `surface`, `control`, `plugins`, `command_run`, `commands` | ~5,700 | 2026-12-03 13:18 UTC, `98281ca` | #26–33; #2, #6, #7, #8 still present. Second pass 2026-12-04 05:02 UTC, `3c2e5d3`: #192–202; #2, #6–8, #26–33 still present. Medium review of the files as they stand, 2026-12-09, `fa46c86`: #491–500. Medium review of the files as they stand (with the newer `plugkeys` and `console`), 2026-12-12 13:06 UTC, `74057b7`: #601–604 (#480 back as #601, #494 back as #604) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #647–652 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #708-710. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #737-742 (#737, #739, #741 held back: came back after a fix) |; Cycle 4 medium review, 2026-12-22 10:10 UTC (`e8076dc4`): #803–805, #803 is #26 again (held back); Cycle 5 medium review, 2026-12-22 13:40 UTC (`48c78cde`): #825–827, #825 came in with #652's fix and #826 is #497 again (both held back); #803 still present; Cycle 6 medium review, 2026-12-22 17:20 UTC (`8b236911`): #841–842, #841 is #740 again (held back); #803 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #911-912. Cycle 8 medium review 2026-12-23, `0b39e885`: #971-972. Cycle 14 medium review 2026-12-30 13:08 UTC, `0d6b2dbd`: #1073-1086. Cycle 15 medium review 2026-12-30 18:52 UTC, `82bcaf2f`: #1228-1232. |
| 3 | Files: open, import, export | `als`, `library`, `sf2`, `sfz`, `multisamp`, `drumsamp`, `convert`, `stems`, `mp3enc`, `files`, `filedlg`, `places`, `prefs`, `single` | ~7,100 | 2026-12-03 13:23 UTC, `98281ca` | #34–43; #3 still present. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #113–126; #36 wider. Third pass 2026-12-04 06:23 UTC, `53c9200`: #232–243. Medium review of the files as they stand, 2026-12-09, `0aa8013`: #501–510 (#43 and #458 back as #501 and #505). Medium review of the files as they stand (with the newer `missing` and `desktop`), 2026-12-12 13:10 UTC, `a57370d`: #605–609 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #653–654 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #711-713, #715, #716. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #743, #744 |; Cycle 4 medium review, 2026-12-22 10:25 UTC (`3bf2903a`): #806–807, #807 is #510 again (held back); Cycle 5 medium review, 2026-12-22 13:50 UTC (`414794dd`): #828–829; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #846–847 Cycle 7 medium review 2026-12-23, `7bd598e7`: #913-914; #932-933 held back (#829, #847 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #973-975; #932 still present. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1087-1102. Cycle 15 medium review 2026-12-30 18:58 UTC, `82bcaf2f`: #1233-1245. |
| 4 | Instruments and effects | `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`, `transform` | ~11,200 | 2026-12-03 13:28 UTC, `98281ca` | #44–53. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #127–145. Third pass 2026-12-04 06:23 UTC, `53c9200`: #244–257. Medium review of the files as they stand, 2026-12-09, `be90d6c`: #511–517 (#131, #138 and #396 back as #512, #511 and #513). Medium review of the files as they stand, 2026-12-12 13:18 UTC, `6a0c96f`: #610–612 (#389's fix doesn't cover #611) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #655–659 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: none new; #655-658 still present (#657 wider: Stutter Repeat), #714 in passing. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #745, #746 |; Cycle 4 medium review, 2026-12-22 10:35 UTC (`16377d7c`): #808; Cycle 5 medium review, 2026-12-22 14:05 UTC (`d766ddb8`): #830–833, #832 is #128 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #848–849 Cycle 7 medium review 2026-12-23, `7bd598e7`: #915-919. Cycle 8 medium review 2026-12-23, `0b39e885`: #976. Cycle 14 medium review 2026-12-30 13:17 UTC, `0d6b2dbd`: #1103-1121. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1246-1253. |
| 5 | Song model and editing | `model`, `editops`, `selkeep`, `actions`, `follow`, `demo`, `demo_song3` | ~7,400 | 2026-12-03 13:32 UTC, `98281ca` | #54–64 (#64 is in `app.rs`, seen in passing). Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #146–155. Third pass 2026-12-04 06:30 UTC, `53c9200`: #262–276. Medium review of the files as they stand, 2026-12-09, `f953797` (the riskier parts of `model.rs`): #518–525; #153 fixed only in part, #154 back as #519. Medium review of the files as they stand, 2026-12-12 13:25 UTC, `13218f8`: #613–616 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #660–667 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #718, #719; #663 (wider) and #665 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #747-755 (#751, #752 held back: brought by #663's and #718's fixes) |; Cycle 4 medium review, 2026-12-22 10:45 UTC (`42162f48`): #809–812, #810 waits for the person (#265/#779); Cycle 5 medium review, 2026-12-22 14:15 UTC (`602e14dd`): #834–836, #834 is #750 again and #835 came in with the #154/#613/#666 fixes (both held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #850–854, #850 is #811 again and #852 is #780 again (both held back); #810 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #920 held back (#811 again), #921-922; #850 still present. Cycle 8 medium review 2026-12-23, `0b39e885`: #981 held back (#665 again); #851's cause found (note in its section). Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1122-1138. Cycle 15 medium review 2026-12-30 19:01 UTC, `82bcaf2f`: #1254-1261. |
| 6a | Interface: main views | `app`, `arrange`, `session`, `detail` | ~15,500 | 2026-12-03 13:38 UTC, `98281ca` | #65–72; #56 and #64 confirmed. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #156–165; #67, #82 wider. Third pass 2026-12-04 06:27 UTC, `53c9200`: #258–261 (read by risk rather than every line); full re-read 2026-12-04 06:42 UTC, `53c9200`: #277–288. Medium review of the files as they stand, 2026-12-09, `af9fea6`: #538–548; #161 fixed only in part, #405 back as #538. Medium review of the files as they stand, 2026-12-12 13:30 UTC, `3cb785a`: #617–623 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #668–682 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #720-724; #669 still present; #647's fix brought #720. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #756, #757 |; Cycle 4 medium review, 2026-12-22 11:00 UTC (`5f6a6407`): #813–817, all came in with #793–798's fixes (held back); Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`): #838 is #669/#672 again (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #855–858, #856 is #804/#805 again and #857 came in with #827's fix (both held back); #813, #815 and #838 still present; #859 (doc comments) to Code quality Cycle 7 medium review 2026-12-23, `7bd598e7`: #923-926; #934-937 held back (#855, #618/#538, #669, #815 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #977-979; #982 held back (#541 again); #937 still present. Cycle 14 medium review 2026-12-30 13:26 UTC, `0d6b2dbd`: #1139-1166. Cycle 15 medium review 2026-12-30 19:09 UTC, `82bcaf2f`: #1262-1282. |
| 6b | Interface: panels and dialogs | `browser`, `clippanel`, `controlbar`, `craftdlg`, `craftui`, `craftdrag`, `craftmeter`, `craftpress`, `device_about`, `device_modes`, `devview`, `dialogs`, `docs`, `glkeep`, `grainview`, `help`, `icons`, `kitview`, `menubar`, `menus`, `rackview`, `theme`, `widgets`, `zoneview` | ~13,500 | 2026-12-03 13:43 UTC, `98281ca` | #73–82. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #166–179. Third pass 2026-12-04 06:42 UTC, `53c9200`: #289–297. Medium review of the files as they stand, 2026-12-09, `48cc10c` (riskiest parts closely, the rest by pattern searches): #526–537. Medium review of the files as they stand (with the newer `drumbusview`), 2026-12-12 13:35 UTC, `035bfb4`: #624–627 (#530 back as #626) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #639, #640 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #683–686 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #725-730. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #758 (held back), #759; #727 not fully fixed (back to fixed in part) |; Cycle 4 medium review (with the new `craftdrag`, `craftmeter`, `craftpress`), 2026-12-22 11:25 UTC (`1d3f8ead`): #818–819; Cycle 5 medium review, 2026-12-22 14:30 UTC (`3871d089`, with console, desktop, missing, plugkeys added): #837; #727 back to fixed in part; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #860–866, #860 is #726 again and #861 is #683 again (both held back) Cycle 7 medium review 2026-12-23, `7bd598e7`: #927-929. Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1167-1180. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1283-1301. |
| 7 | Tests and the rest | the test modules in `engine.rs` (from line 5399, skipped in part 1), `golden`, `stress`, `codec_tests`, `bench`, `main`, `build.rs`, `manual_pdf`, `alloc_count` and the golden data in `tests/` (every other file in `src/` is in a part above) | ~5,000 | 2026-12-03 13:47 UTC, `98281ca` | #83–96. Second pass 2026-12-03 14:25 UTC, `bfb3e93`: #180–191; #90 wider. Third pass 2026-12-04 06:42 UTC, `53c9200`: #298–304. Medium review of the test modules (by risk) and the other files as they stand, 2026-12-09, `4581c79`: #549–556; #186 back as #549. Medium review of the changes merged since `b66a0fa`, 2026-12-11 13:05 UTC, `5315132`: #588, #589. Medium review of the files as they stand (with the newer `test_dir` and `testui`), 2026-12-12 13:41 UTC, `5e537e9`: #628–630 (#184 back as #629) Medium review asked for of all parts, 2026-12-16 19:31 UTC, `1b8de96` (it reported only the code changed most recently): #638 High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #687–688 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #731 (engine.rs test modules read in part). Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): none |; Cycle 4 medium review, 2026-12-22 11:35 UTC (`293462b9`): #820–821 (both in the new torture run); Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`, with test_dir and testui added): #839–840, #839 came in with #800's fix (held back); Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): #867; #840 still present Cycle 7 medium review 2026-12-23, `7bd598e7`: #938 held back (#867 again). Cycle 8 medium review 2026-12-23, `0b39e885`: #980; #938 still present. Cycle 14 medium review 2026-12-30 13:32 UTC, `0d6b2dbd`: #1181-1183. Cycle 15 medium review 2026-12-30 19:16 UTC, `82bcaf2f`: #1302-1304. |
| 8 | Tools, build scripts and workflows | `tools/`, `build-linux.sh`, `.github/`, `assets/linux/` | ~1,500 | 2026-12-03 14:03 UTC, `cf199d9` | #97–112; #14–16 still present, #11–13 fixed in the code. Third pass 2026-12-04 06:42 UTC, `53c9200`: #305–315; #14–16 and #97–112 still present. Medium review of the files as they stand, 2026-12-09, `cdd0794`: #557–568; #342 and #434 fixed only in part, #102 back as #560. Medium review of the files as they stand, 2026-12-12 13:46 UTC, `715c493`: #631–637 (#429 back as #637, #568 back as #636) High review asked for of all parts, 2026-12-17 21:50 UTC, `77b511c`, each part's files named: #689–693 Medium review asked for one part at a time, 2026-12-20 10:29-11:10 UTC, `156ab2cb`: #732-734; #689 and #692 still present. Cycle 2 medium review, one part at a time, 2026-12-20 22:50 to 2026-12-21 00:50 UTC (`cad1cec2` to `013cc3ae`): #760 |; Cycle 4 medium review, 2026-12-22 11:45 UTC (`1c635b1a`): nothing important; Cycle 5 medium review, 2026-12-22 14:40 UTC (`ce01cb8d`): nothing important; Cycle 6 medium review, 2026-12-22 18:00 UTC (`5588ec64`): nothing important Cycle 7 medium review 2026-12-23, `7bd598e7`: #930-931; #939 held back (#100 again). Cycle 8 medium review 2026-12-23, `0b39e885`: nothing. Cycle 14 medium review 2026-12-30 13:36 UTC, `0d6b2dbd`: #1184-1194. Cycle 15 medium review 2026-12-30 19:20 UTC, `82bcaf2f`: #1305-1310. |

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
move the finding to `FIXED.md`. On 2026-12-30 the list holds 18 High, 74 Medium and 59 Low findings
and 0 Info: 116 open, 1 fixed in part and 34 fixed and not yet verified
(verified findings are in `FIXED.md`, see "How findings are tracked").

The open findings are also sorted by shared cause into fix groups, one change each, in
[`review/fix-groups.md`](review/fix-groups.md). Keep it in step: a new finding gets a group, a removed
one leaves its group.

The fixes no test can show (they need hardware, a Mac, the installer, a GitHub event or the person's
go-ahead) have a try-out each in [`docs/TRY-OUTS.md`](docs/TRY-OUTS.md); keep it in step too.

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1213 | Audio engine | High | Grouping a hosted plug-in into a rack while it runs puts its patch back to the one last stored in the Set, or to its defaults if none was stored | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 19:47 |  |
| 21 | Audio engine | Medium | The output waits on a lock shared with the input callback | Fixed, not yet verified | 2026-12-03 13:10 | 2026-12-08 15:20 |  |
| 220 | Audio engine | Medium | After the output device changes rate, recording runs at the wrong speed again | Fixed, not yet verified | 2026-12-04 06:00 | 2026-12-04 07:33 |  |
| 1052 | Audio engine | Medium | Sound card input never comes back after its device is unplugged | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 16:56 |  |
| 1212 | Audio engine | Medium | Notes sent to outside gear are cut after about a millisecond when they come from another track, or are held by Latch, Note Length or Echo | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1214 | Audio engine | Medium | Pressing Back to Arrangement while playing silences held notes on every track, including tracks that were already playing the arrangement | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1215 | Audio engine | Medium | Moving the playhead while a note sounds leaves silence if the new place is inside a long note of the same pitch | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1216 | Audio engine | Medium | A clip or scene launched during a count-in from the Set's start begins at once instead of on the bar | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1217 | Audio engine | Medium | With Network Sync on and other copies playing, starting the transport by launching a clip or scene plays it out of step with them | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1218 | Audio engine | Medium | After a count-in from the Set's start, plug-ins and devices are told a sample and seconds position that is ahead by the whole count-in | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1219 | Audio engine | Medium | A note passed from another track hangs if the receiving track stops hearing its input while the note is down | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1220 | Audio engine | Medium | Audio drops out for up to 63 samples whenever a session clip is replaced or stopped in the middle of a block, which is heard as a click | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1221 | Audio engine | Medium | A drum kit inside an instrument rack plays its pads without their own effects, sends and return chains | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1222 | Audio engine | Medium | Hardware following AbleCraft's MIDI clock runs one clock tick late, about 21 ms at 120 BPM. After Start or Continue, the first timing clock marks the position itself, but `clock_acc` starts at `passed` (0 on a sixteenth), so the first tick goes out 1/24 beat after the downbeat | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1227 | Audio engine | Medium | Freezing or bouncing a session MIDI clip ignores its launch Velocity setting, so it comes out louder or softer than it played | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:30 |  |
| 1223 | Audio engine | Low | The metronome misses or fails to accent the loop's first beat when the loop's length isn't a whole number of clicks or bars | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1224 | Audio engine | Low | A sidechained effect in a drum kit's return chain ducks too early when a pad has an effect with latency | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:26 |  |
| 1225 | Audio engine | Low | A delay or reverb in a rack chain that was muted or soloed out plays its old tail when the chain comes back | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1226 | Audio engine | Low | A CC Control in a muted or soloed-out chain of a MIDI effect rack still sends its controllers to the instrument | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:04 |  |
| 1228 | Security and network | Medium | An assistant's script_write can replace what the person typed, even though the version check is meant to stop that | Fixed, not yet verified | 2026-12-30 18:52 | 2026-12-30 20:35 |  |
| 1229 | Security and network | Medium | Network Sync pulls copies out of step when one Set's bar isn't a whole number of beats (7/8, 5/8) and another's bar is different | Fixed, not yet verified | 2026-12-30 18:52 | 2026-12-30 20:35 |  |
| 1231 | Security and network | Medium | A script can run far past its 10 s limit and keep the window sluggish | Fixed, not yet verified | 2026-12-30 18:52 | 2026-12-30 20:35 |  |
| 1232 | Security and network | Medium | Wrongly typed values inside a note are silently replaced by defaults, so an assistant or script can write a clip with every note in the wrong place | Fixed, not yet verified | 2026-12-30 18:52 | 2026-12-30 20:35 |  |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Fixed, not yet verified | 2026-12-03 02:32 | 2026-12-05 22:43 |  |
| 416 | MIDI | Medium | On Windows, Rescan MIDI Inputs drops every keyboard that was already connected | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-05 22:28 |  |
| 1230 | MIDI | Medium | A MIDI file with an enormous track name can freeze AbleCraft or use up its memory when imported | Fixed, not yet verified | 2026-12-30 18:52 | 2026-12-30 20:38 |  |
| 369 | MIDI | Low | A MIDI port plugged in while the inputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-05 12:33 | 2026-12-05 22:28 |  |
| 444 | MIDI | Low | If opening the MIDI outputs takes more than 3 s, AbleCraft starts with none | Fixed, not yet verified | 2026-12-05 14:21 | 2026-12-05 22:28 |  |
| 491 | MIDI | Low | A MIDI output plugged in or out while the outputs open can be opened twice or skipped | Fixed, not yet verified | 2026-12-09 07:05 | 2026-12-09 14:20 |  |
| 1233 | Interface | High | A long arrangement clip whose sample is missing can freeze the window | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:20 |  |
| 1262 | Interface | High | Recording into a playing Session clip with Overdub off (the default) keeps only the last-released note of a chord or overlapping legato phrase. record_note erases every clip note that overlaps the finished note, including notes recorded a moment earlier in the same pass | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1263 | Interface | High | Pressing Stop while recording throws away MIDI notes still held down, so a held final chord is never recorded. stop() and stop_pressed() (2290) clear rec_notes without writing them | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1264 | Interface | High | Opening another Set or making a new one while audio is being recorded loses the take, or puts it in the wrong Set. fresh_set_view only stops the engine | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1265 | Interface | High | Quitting or opening another Set during an audio recording can lose the take without a question | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1266 | Interface | High | A hosted plug-in's sound can be lost or reset when its track or device is deleted and brought back with Undo, or when it is duplicated or copied | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:47 |  |
| 1283 | Interface | High | Opening a Multi Sampler zone whose sample file is missing wipes the zone's End and then its Start, without anyone touching them | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 20:13 |  |
| 1284 | Interface | High | Choosing Don't Save and then cancelling the Open file picker leaves the changed Set marked as saved | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 19:35 |  |
| 727 | Interface | Medium | The fix for the window going black after a plug-in editor opens or closes works only on Windows | Fixed, not yet verified | 2026-12-20 11:02 | 2026-12-24 02:51 |  |
| 788 | Interface | Medium | On Linux with AbleCraft on GLX, a plug-in editor's EGL context is later saved as AbleCraft's own and made current again (#727's fix) | Fixed, not yet verified | 2026-12-21 05:05 | 2026-12-21 21:49 |  |
| 1085 | Interface | Medium | Keyboard shortcuts used in a plug-in's window also play notes | Fixed, not yet verified | 2026-12-30 13:08 | 2026-12-30 14:30 |  |
| 1267 | Interface | Medium | Following an external MIDI clock can change the tempo on screen while playback keeps the old one. follow_clock calls tempo_outside_history, which changes the Set but does not hand it to the engine | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:35 |  |
| 1268 | Interface | Medium | Dropping several audio files from the desktop on an Arrangement track keeps only the last one | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:24 |  |
| 1269 | Interface | Medium | Delete can remove the clips in an old time selection instead of what was picked last | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:24 |  |
| 1270 | Interface | Medium | Commands act on a clip that is not on screen after switching between Session and Arrangement, because the picked clip survives the switch | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:24 |  |
| 1271 | Interface | Medium | A note played on the computer keyboard can sound on after its key is let go. handle_keys skips key releases while a text field or Rename is active, while Ctrl or Alt is held (7613), and after the computer keyboard is switched off (7753). release_stuck_notes only covers loss of window focus | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:04 |  |
| 1272 | Interface | Medium | Capture MIDI gets wrong note times when the tempo changes while the transport is stopped. idle_clock multiplies all the time since AbleCraft started by the current tempo, so a small tempo change shifts every later stamp by many beats | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1275 | Interface | Medium | Recording in a newly opened Set can add notes to one of its existing takes instead of starting a new one. replace_song clears neither take_pass nor rec_notes, which stop() does clear, and track uids are reused between Sets | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1278 | Interface | Medium | Closing AbleCraft after changing a sound only in a plug-in's own window can lose that sound without asking. read_engine writes the window's parameter edits straight into the Set but never marks it modified | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:47 |  |
| 1279 | Interface | Medium | Dragging several selected notes to the edge of the editor flattens the chord or phrase | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:19 |  |
| 1280 | Interface | Medium | The mixer under the Arrangement and in the Second Window cannot be scrolled sideways, so tracks past its right edge cannot be reached there. mixer_row places its strips by session_scroll_x, but only the Session View's own drawing changes or limits that value | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:20 |  |
| 1282 | Interface | Medium | After a time signature change, clips, selections and the loop can snap to places beside the drawn bar lines. snap rounds to multiples of the grid counted from beat 0, while the bar lines (501-512) restart at each signature change | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:20 |  |
| 1285 | Interface | Medium | Use It on an assistant's proposal replaces the person's unsaved script with no question | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 21:52 |  |
| 1286 | Interface | Medium | The Automation Arm button does nothing | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 21:52 |  |
| 1287 | Interface | Medium | After a script prints as many lines as the output list keeps, everything that follows is dropped, including the error line and the list of changes | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 21:52 |  |
| 1288 | Interface | Medium | Only the first few stored macro variations of a rack can be reached | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1289 | Interface | Medium | A device inside a rack chain shows only the controls that fit; the rest can't be seen, edited or mapped to a macro there | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1290 | Interface | Medium | Effects on a drum pad past the first few can't be reached | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1292 | Interface | Medium | Extract Chain turns a silenced chain back on | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 20:38 |  |
| 1293 | Interface | Medium | Dragging the Pitch box in the clip panel flattens a chord at the end of the note range | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 21:19 |  |
| 1294 | Interface | Medium | The crossfader's position is not part of the Set | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 20:30 |  |
| 1296 | Interface | Medium | Tags a person adds to a sample disappear or land on other files when samples share a name | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 20:13 |  |
| 424 | Interface | Low | An effect added to an empty drum pad names its chain after the wrong note | Fixed, not yet verified | 2026-12-05 13:27 | 2026-12-07 17:16 |  |
| 531 | Interface | Low | Velocity Ramp uses the old values on the frame they are dragged or reset | Fixed, not yet verified | 2026-12-09 07:44 | 2026-12-09 16:40 |  |
| 603 | Interface | Low | Typing in AbleCraft's own Console or second window plays notes while a plug-in editor is open | Fixed, not yet verified | 2026-12-12 13:06 | 2026-12-13 01:30 |  |
| 1045 | Interface | Low | Feature: a Script window where the person and the AI write and run the same scripts | Fixed, not yet verified | 2026-12-28 20:38 | 2026-12-29 20:00 |  |
| 1206 | Interface | Low | The note editor's insert mark stays when another clip is shown, so pasted notes can land past a shorter clip's end | Fixed, not yet verified | 2026-12-30 16:37 | 2026-12-30 21:24 |  |
| 1207 | Interface | Low | An assistant's edit lets go of the locator the person picked | Fixed, not yet verified | 2026-12-30 16:37 | 2026-12-30 21:24 |  |
| 1273 | Interface | Low | Launching a scene that has a tempo or time signature adds an undo step and clears Redo even when the Set already has those values | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:19 |  |
| 1274 | Interface | Low | Playing notes in record mode makes empty undo steps when no track actually records them. record_note calls changed() at its end even when its list of recording tracks is empty | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 19:35 |  |
| 1276 | Interface | Low | Paste Bounced Audio can render a clip through an unrelated track after another Set is opened. clip_src keeps the old Set's track uid, and the new Set can have a different track with that uid | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:24 |  |
| 1277 | Interface | Low | Opening a Set can be refused with "the Set on screen changed while it loaded" although nobody edited anything | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:35 |  |
| 1281 | Interface | Low | The crossfader A and B buttons do nothing on a MIDI track without an instrument, yet each click adds an empty undo step. mixer_strip's branch for such tracks copies back only mute, solo and arm, while strip_buttons still draws the A/B buttons and changes nt.xfade | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:19 |  |
| 1291 | Interface | Low | The high edge of a narrow key, velocity or chain-select zone can't be dragged | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1295 | Interface | Low | Ctrl + wheel zoom in the sample view runs away from the pointer instead of zooming around it | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1297 | Interface | Low | Turning the wheel over a menu or floating window also scrolls the panel beneath it, and in a drum kit it changes the Set | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1298 | Interface | Low | Edit > Delete is greyed out for a picked device on Main or a return track, although the Delete key removes it and Cut and Copy are enabled | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 21:24 |  |
| 1299 | Interface | Low | Add Interval can freeze the window on a clip with very many notes | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 21:19 |  |
| 1300 | Interface | Low | The clip panel shows Global for a clip whose own launch quantization is 4 Bars, 8 Bars or a triplet | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 1301 | Interface | Low | The Auto Pan's display shows the wrong speed | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:00 |  |
| 717 | Instruments and effects | High | Drum kits that were put in stopped making their sound after an update | Open | 2026-12-20 11:00 |  |  |
| 1246 | Instruments and effects | High | The Chorus in Ensemble mode gets louder and louder without end when Feedback is near its top | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:35 |  |
| 1247 | Instruments and effects | Medium | Duo Synth's Plucked engine plays sharp, more so on higher notes and at brighter Shape settings | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:52 |  |
| 1248 | Instruments and effects | Medium | Cycle Blend can turn a sample with a DC offset into a loud DC-like sound, or into silence | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:52 |  |
| 1249 | Instruments and effects | Medium | Resonant Body gets much louder and more distorted the lower Tune is, and at higher sample rates | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:52 |  |
| 1250 | Instruments and effects | Medium | The Bus Compressor's Auto release holds the level down for over a second after a single short peak | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:52 |  |
| 1253 | Instruments and effects | Medium | The Bounce MIDI effect asks for memory on the audio thread in every block, even with no notes playing | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:48 |  |
| 1251 | Instruments and effects | Low | Letting go of an Electric Piano key can make the note ring longer than holding it | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 20:52 |  |
| 1302 | Tests and startup | Medium | The full test run can fail at random because two tests write to the program-wide tuning table while other tests render with it | Fixed, not yet verified | 2026-12-30 19:16 | 2026-12-30 21:44 |  |
| 1303 | Tests and startup | Medium | AbleCraft crashes at startup when any argument isn't valid Unicode | Fixed, not yet verified | 2026-12-30 19:16 | 2026-12-30 21:44 |  |
| 183 | Tests and startup | Low | After a plug-in was loaded, a window error is lost and the exit code is 0 | Fixed in part | 2026-12-03 14:25 | 2026-12-05 21:13 |  |
| 688 | Tests and startup | Low | Opening a Set while AbleCraft runs turns over the log files, pushing out the running window's log | Fixed, not yet verified | 2026-12-17 21:50 | 2026-12-20 19:12 |  |
| 1304 | Tests and startup | Low | The PDF manual prints a question mark where the text names the ▶ button | Fixed, not yet verified | 2026-12-30 19:16 | 2026-12-30 21:44 |  |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 103 | Build and release | High | The macOS builds are not notarized, so macOS blocks them | Open | 2026-12-03 14:03 | | |
| 305 | Build and release | High | The macOS build is likely to refuse third-party plug-ins | Fixed, not yet verified | 2026-12-04 06:42 | 2026-12-04 07:33 |  |
| 1184 | Build and release | High | Uninstalling on Windows can delete every script the person wrote and saved, without saying so | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:01 |  |
| 1211 | Build and release | High | The macOS Intel package can't be made: the disk image runs out of space, so no platform gets a release | Fixed, not yet verified | 2026-12-30 18:37 | 2026-12-30 18:37 |  |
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
| 1309 | Build and release | Low | The Linux install reports success but installs nothing usable when the chosen folder already holds a folder named `ablecraft` | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1306 | CI | Medium | The Rust cache holds nothing, so every CI job compiles all dependencies from scratch | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-08 18:18 |  |
| 430 | CI | Low | A push to main can cancel main's own release halfway through its upload | Fixed, not yet verified | 2026-12-05 14:19 | 2026-12-08 18:18 |  |
| 1185 | CI | Low | The newest commit's release can be dropped when an older run is re-run or Build is started by hand | Fixed, not yet verified | 2026-12-30 13:36 | 2026-12-30 15:43 |  |
| 1310 | CI | Low | A deleted branch's fix-list issue can come back open and stay open | Fixed, not yet verified | 2026-12-30 19:20 | 2026-12-30 22:14 |  |
| 1234 | Files | Medium | A drum pad in a Live Set that plays a synth, or a sampler inside an Instrument Rack, loses devices without a word | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:13 |  |
| 1235 | Files | Medium | An unwarped audio clip that is transposed or detuned in a Live Set opens with the wrong start and length | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 21:40 |  |
| 1236 | Files | Medium | SFZ regions meant only for legato playing sound on every note, on top of the normal ones | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:48 |  |
| 1237 | Files | Medium | An SFZ zone whose sample isn't found is dropped for good | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:13 |  |
| 1238 | Files | Medium | An older device preset (version 1) whose sample can't be opened loses the sample's path | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:13 |  |
| 1240 | Files | Medium | SFZ instruments that shift their keys with `note_offset` or `octave_offset` in `<control>` load on the wrong keys | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:48 |  |
| 1241 | Files | Medium | SFZ regions with `pitch_keycenter=sample` or `pitch_keytrack=0` play at the wrong pitch | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:48 |  |
| 1243 | Files | Medium | On Linux and macOS, an empty `XDG_CONFIG_HOME` makes AbleCraft keep its settings, autosaves and libraries in whatever folder it was started from | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:13 |  |
| 1208 | Files | Low | Extract Groove misses a hit exactly at the start of the clip | Fixed, not yet verified | 2026-12-30 16:37 | 2026-12-30 21:40 |  |
| 1210 | Files | Low | A rack preset saved between the first #1090 fix and 2ba86ae7 still loads with its old Set's sidechain and modulator ids | Fixed, not yet verified | 2026-12-30 17:36 | 2026-12-30 20:13 |  |
| 1239 | Files | Low | SFZ files that write `loopmode` instead of `loop_mode` don't loop as asked | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:48 |  |
| 1242 | Files | Low | Dropping in a rack or device preset (.adg/.adv) with missing samples says nothing about them | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 20:13 |  |
| 1244 | Files | Low | Extract Groove counts notes that are switched off | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 21:40 |  |
| 1245 | Files | Low | Convert Drums to MIDI can put a drum note at the start of a clip where nothing is hit | Fixed, not yet verified | 2026-12-30 18:58 | 2026-12-30 21:40 |  |
| 1209 | Code quality | Low | A doc line about Audio Quantize sits on another test | Fixed, not yet verified | 2026-12-30 16:37 | 2026-12-30 22:20 |  |
| 1311 | Code quality | Low | The choice of what a MIDI effect does to the block's notes is written out three times | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1312 | Code quality | Low | The new Device::each_deep repeats the walk through rack chains and kit returns that five nested functions in the same file still write by hand | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1313 | Code quality | Low | The new Track::each_clip_mut writes out once more the list of a track's clips that seven other places spell out as one long iterator chain | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1314 | Code quality | Low | Six tests cut one routine out of the Windows setup script with the same split expression | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:14 |  |
| 1315 | Code quality | Low | click_track_menu builds its own headless window, text search and mouse click although testui::Harness already does all three | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1316 | Code quality | Low | The new clip editor tests write the move, press and release frames of a click by hand three times | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1317 | Code quality | Low | Tests spell out a whole tempo lane point by point although editops' tests already have a tempo_lane helper | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1318 | Code quality | Low | Three new tests look a device's control up by hand instead of calling Device::get | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1319 | Code quality | Low | The new empty-band sample test makes its temp folder by hand instead of with TestDir. a_sample_in_the_empty_band_goes_on_the_timeline (app.rs:13746-13756) joins temp_dir with the process id, creates the folder and removes only the file at the end; the other tests were moved to test_dir::TestDir in #873 and #905 | Fixed, not yet verified | 2026-12-30 19:28 | 2026-12-30 22:20 |  |
| 1254 | Song model and editing | High | A Set file with a huge launch quantization freezes the audio engine and then the window as soon as a clip or scene is launched | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 20:35 |  |
| 1252 | Song model and editing | Medium | The Quantize note tool squashes short notes to almost nothing | Fixed, not yet verified | 2026-12-30 19:09 | 2026-12-30 21:19 |  |
| 1255 | Song model and editing | Medium | Changing the Seg | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 20:38 |  |
| 1256 | Song model and editing | Medium | Consolidating clips whose envelopes have bent (Alt+dragged) segments straightens the bends, so the sound changes | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 20:30 |  |
| 1258 | Song model and editing | Medium | Continue Playback (Shift+Space) starts from the insert marker, exactly like Play, instead of carrying on from where playback stopped | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 20:26 |  |
| 1259 | Song model and editing | Medium | When Consolidate fails to render or write the audio, the person is told 'No clips there to consolidate' instead of the real error | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 20:30 |  |
| 1261 | Song model and editing | Medium | Turning the audio engine off while recording leaves the recording half open, so the next recording goes into the old take | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 19:35 |  |
| 1257 | Song model and editing | Low | Consolidating a time range that holds only deactivated audio clips replaces them with a new, active, silent audio file | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 20:30 |  |
| 1260 | Song model and editing | Low | Dragging a warp marker that sits between two close neighbours can put it past the next marker, so the audio jumps backwards there | Fixed, not yet verified | 2026-12-30 19:01 | 2026-12-30 21:19 |  |

## Findings in full, by category

- [Audio engine](review/audio-engine.md) (19)
- [Security and network](review/security-and-network.md) (5)
- [MIDI](review/midi.md) (5)
- [Interface](review/interface.md) (50)
- [Files](review/files.md) (14)
- [Instruments and effects](review/instruments-and-effects.md) (8)
- [Song model and editing](review/song-model-and-editing.md) (9)
- [Tests and startup](review/tests-and-startup.md) (5)
- [Build and release](review/build-and-release.md) (21)
- [CI](review/ci.md) (5)
- [Tools and check scripts](review/tools-and-check-scripts.md) (0)
- [Code quality](review/code-quality.md) (10)
