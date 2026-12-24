# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(32).md`](../ISSUES(32).md).

### - [x] 1019. An SFZ #include written with backslashes (sub\file.sfz) is not found on Linux and macOS, so the instrument loads there as 'no samples in it' or with regions missing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:28 UTC. with_includes turns the #include name's backslashes into slashes (as parse does for sample paths) before making it a path; the plain-path check (no .., no drive, no link out) still applies to the result
- **To verify:** sfz::tests::an_include_written_with_backslashes_is_found (Main.sfz with #include "sub\\r.sfz": 1 zone). On Linux (WSL Fedora, 2026-12-24) it fails without the fix (no samples) and passes with it; CI's Linux and macOS test jobs run it; Windows full suite 1135

`src/sfz.rs:356`: `with_includes` makes the #include name a path with `Path::new(name)` as written; sample paths get `.replace('\\', "/")` in parse, include names don't. On Windows `#include "programs\regions.sfz"` works; on Unix the name is one component holding a literal backslash, so the include is skipped as 'couldn't be read'. Many SFZ libraries are made on Windows and keep their regions in include files (#975).

**Fix:** Normalise the name as sample paths are (`replace('\\', "/")`) before `Path::new`, keeping the plain-path check after it. Test: Main.sfz with `#include "sub\\r.sfz"`, sub/r.sfz holding a region for tone.wav: load() gives 1 zone (fails on Linux and macOS today; CI's runners catch it).
