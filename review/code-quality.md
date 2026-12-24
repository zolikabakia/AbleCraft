# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.
- **Note:** 2026-12-17 22:58 UTC. Its Fix line (keep using a branch and a pull request) is out of date: since 2026-12-13 the person's rule is to push every finished change straight to `main` (CLAUDE.md).

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 1033. The new model::TEMPO range is applied by spelling out `.clamp(*crate::model::TEMPO.start(), *crate::model::TEMPO.end())` eleven times instead of through one helper (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 07:05 UTC, commit `7482c972` (Cycle 12 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 07:01 UTC. One model::clamp_tempo(bpm) beside TEMPO, used at the 11 clamps that spelled the range out (als.rs x2, app.rs x2, controlbar.rs x2, engine.rs, mcp.rs x2, model.rs x2), keeping the rounding around it at tap tempo and the tempo nudge; the TEMPO.contains checks stay. No behaviour change
- **To verify:** The tempo, als import, clock and tap tests and the full suite pass unchanged (1140); TEMPO.start() appears only in clamp_tempo

`src/model.rs:2107`: The same clamp is written out at src/als.rs:518, src/als.rs:1213, src/app.rs:2643, src/app.rs:7580, src/controlbar.rs:254, src/controlbar.rs:443, src/engine.rs:3999, src/mcp.rs:325, src/mcp.rs:348, src/model.rs:2112 and src/model.rs:3375; als.rs and app.rs already `use crate::model::*` and still write the full path.

**Fix:** One `model::clamp_tempo(bpm)` beside TEMPO, used at all 11 (keeping the rounding around it at app.rs:2643 and controlbar.rs:443); the `TEMPO.contains` checks stay. The tempo tests pass unchanged; grep finds `TEMPO.start()` only in the helper.

### - [x] 1034. glkeep's tests module keeps the doc comment of the removed fake helper, now sitting above fresh(), which it doesn't describe (#1024 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 07:05 UTC, commit `7482c972` (Cycle 12 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 07:30 UTC. The stale line above glkeep's tests' fresh() (left from the moved fake helper, and already on fake::set) now says what fresh() does: forgets AbleCraft's API on this thread and zeroes the make-current / let-go counters. Comment only
- **To verify:** Build, clippy and the full suite pass (1142); fresh()'s doc describes fresh()

`src/glkeep.rs:481`: #1024 moved `fake(egl, glx)`/`now(api)` into `mod fake` but left `/// The stand-in: EGL's and GLX's state on this thread, AbleCraft's API not yet known.` behind; it now documents `fn fresh()` (glkeep.rs:482), which only resets the counters. The same text already sits on `fake::set`.

**Fix:** Delete the line or replace it with a true one (forgets AbleCraft's API and zeroes the counters). Comment only.
