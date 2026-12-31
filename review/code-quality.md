# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(57).md`](../ISSUES(57).md).

### - [x] 1577. Two comments are left on the wrong item or about code that is gone (rest of #1568 and #1571) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 11:40 UTC, commit `a087c587` (Cycle 18 validation)
- **Fixed:** 2026-12-31 12:20 UTC. The one comment is gone, the other stands above its test
- **To verify:** by reading: `src/theme.rs`, `src/clippanel.rs`

`src/theme.rs:976`: Example: The comment says the theme is shared between tests; it isn't.

**Fix:** In src/theme.rs:976 delete "takes its turn with the other tests that switch the app-wide theme"; in src/clippanel.rs:1577 move the doc comment "Start and End with Loop off ..." from `launch_quant_tests` to `start_stays_before_the_end_and_can_pass_the_loop`.
