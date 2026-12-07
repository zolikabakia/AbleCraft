# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.

`REVIEW.md` rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 481. `stems::separate`'s doc comment sits on `MAX_SECS` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-07 01:31 UTC, commit `d1496dd` (verifying the fixes, on the uncommitted tree)
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. `stems::separate`'s doc comment is back on it; `MAX_SECS` has its own.

`src/stems.rs:74`: the fix for #43 put `MAX_SECS` and `fits` between `separate` and its doc comment, so "Splits a mix (one or two channels at `sr`) into vocals, drums, bass and other..." now opens `MAX_SECS`'s doc and `separate` has none (the same slip as #339 and #351).

**Fix:** move those two lines down to just above `pub fn separate`.
