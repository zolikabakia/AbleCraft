# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(34).md`](../ISSUES(34).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 1015. glkeep's real-GL test module declares dlopen and dlsym again (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 03:30 UTC, commit `29406bdd` (Cycle 10 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 04:19 UTC. real_gl_tests no longer declares dlopen/dlsym itself: the Linux sys module's two are pub(super) and the test module uses them. Test-only
- **To verify:** Built and run on Linux (WSL Fedora, 2026-12-24): no warnings, the 9 glkeep tests pass including both real_gl_tests (software GL); the CI 'Real OpenGL keep' step passes; Windows full suite 1130

`src/glkeep.rs:568`: `real_gl_tests` (src/glkeep.rs:568-571) declares its own extern `dlopen`/`dlsym`, which the Linux `sys` module (:219-222) already declares under the same cfg.

**Fix:** Make `sys`'s two `pub(super)` and use them in `real_gl_tests`. Test-only; the Linux CI real-GL step passes.
