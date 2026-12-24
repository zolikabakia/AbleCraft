# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

### - [x] 1030. An SFZ #include line with a trailing // comment is not found, so the regions in that file are missing (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 07:05 UTC, commit `7482c972` (Cycle 12 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 06:58 UTC. with_includes takes the name through include_name: the text between the line's first pair of quotes, or - written without quotes - the text up to a // comment; then the backslash fix (#1019) and the plain-path check as before
- **To verify:** sfz::tests::an_include_with_a_comment_after_it_is_found (#include "sub/r.sfz" // regions: 1 zone, no 'couldn't be read' note); on the old code it fails (no samples in it) - tried 2026-12-24; the other include tests and the full suite pass (1140)

`src/sfz.rs:358`: `with_includes` takes the name from the raw line with `rest.trim().trim_matches('"').trim()`: for `#include "map/keys.sfz" // key switches` that leaves `map/keys.sfz" // key switches`, so the include is skipped and its regions don't load. parse() strips // comments on every other line, but with_includes runs before parse() on uncleaned text.

**Fix:** Cut the line at the first // outside the quotes, or take the text between the first pair of double quotes, before the backslash replace and plain-path check. Test: Main.sfz with `#include "sub/r.sfz" // regions`, sub/r.sfz holding one region: load() gives 1 zone and no 'couldn't be read' note (today: 'no samples in it').
