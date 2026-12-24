# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(41).md`](../ISSUES(41).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 1043. paste_piece's doc comment now sits above the new lanes_of helper, and paste_piece itself has none (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 08:15 UTC. paste_piece's two doc lines moved back directly above fn paste_piece; lanes_of keeps only its own doc. Comments only
- **To verify:** Build, clippy and the full suite pass (1142); paste_piece's doc sits on paste_piece, lanes_of's on lanes_of

`src/model.rs:4082`: #1031's fix put `lanes_of` between paste_piece's doc lines (4082-4083) and `fn paste_piece` (4090): lanes_of's doc now opens by describing another function, and paste_piece has no doc.

**Fix:** Move lines 4082-4083 down directly above `fn paste_piece`. Comments only.

### - [x] 1044. The new SFZ include-with-a-comment test copies the backslash-include test line for line; only the #include line differs (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 08:15 UTC. One test helper load_with_include(tag, main, extra) writes tone.wav, sub/r.sfz with one region, any extra files and Main.sfz and loads it; the three include tests use it, each keeping its own Main.sfz text and asserts (the first one's include moved from map/keys.sfz to sub/r.sfz, the same check). Test-only
- **To verify:** The SFZ tests pass (16; full suite 1142); with #1030's name parsing taken out an_include_with_a_comment_after_it_is_found still fails - tried 2026-12-24

`src/sfz.rs:676`: `an_include_with_a_comment_after_it_is_found` (sfz.rs:676-686) repeats `an_include_written_with_backslashes_is_found` (661-671): TestDir, tone.wav, sub/r.sfz with the same region line, Main.sfz, load, one zone; `an_instrument_with_its_regions_in_an_include_loads_them` (619-630) builds the same under map/keys.sfz.

**Fix:** One test helper `load_with_include(main_text)` writing tone.wav, sub/r.sfz and Main.sfz and returning `load(...)`; each test keeps its own Main.sfz line and asserts. The same tests pass and still fail with their fixes taken out.
