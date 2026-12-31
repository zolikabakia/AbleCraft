# Code review findings: Tools and check scripts

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

The cleanup script `tools/remove-unused-files.ps1` was checked closely: it reads each crate's
name and version from its own `Cargo.toml`, matches them against `Cargo.lock`, and stops if the
lock lists fewer than 300 packages, so it cannot delete the wrong vendored crate (see #111 for its
one weak spot).

### - [x] 1398. When a GitHub build fails on a compile error, the "Errors" annotation leaves out the error itself and its file and line (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:56 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:43 UTC. The colour codes Cargo writes on GitHub are taken off before the errors are looked for
- **To verify:** `a_failed_builds_errors_are_shown` (a real failing Cargo build, with colours always and never); on GitHub: `docs/TRY-OUTS.md`

`tools/show-build-errors.sh:6`: The workflows' Rust set-up makes Cargo print in colour (CARGO_TERM_COLOR=always, #1322), so colour codes stand before `error` and `-->`, and the patterns `^error` and `^ *--> ` never match. Example: Tried locally with a type error and CARGO_TERM_COLOR=always: the annotation held only `could not compile ... due to 1 previous error`. With CARGO_TERM_COLOR=never the same script printed `error[E0308]: mismatched types` and `--> src\main.rs:1:25`. All three packaging jobs (macOS, Linux, Windows) use this script.

**Fix:** Strip the colour codes from build.log before both greps (and from the log's tail), or set CARGO_TERM_COLOR=never on the packaging steps.
