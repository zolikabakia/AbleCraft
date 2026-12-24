# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(39).md`](../ISSUES(39).md).

### - [x] 1038. An SFZ #include line inside a /* ... */ block comment is still read, so regions the author commented out load as well (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 09:04 UTC. parse()'s comment stripping is one helper, strip_comments(line, &mut in_block), and with_includes walks lines through it too: an #include line inside a /* ... */ block is no include (it goes on unchanged, parse leaving the comment out). The include's own file used to be read and pasted into the block, where its first */ closed the outer block early and its regions loaded; it also used up size and tries
- **To verify:** sfz::tests::an_include_in_a_block_comment_is_left_out (a commented-out include of a.sfz - which has a comment of its own - and a live one of b.sfz: 1 zone, b's, and only one file read); with the include walk reading raw lines it fails (2 zones) - tried 2026-12-24; full suite 1143

`src/sfz.rs:357`: `with_includes` runs on the raw text before parse() removes comments and handles any line starting with #include, not knowing whether a /* block is open. `/*\n#include "old_mapping.sfz"\n*/\n#include "mapping.sfz"` loads both: overlapping zones play two layers, and the commented-out include uses up size and try budget.

**Fix:** Keep parse()'s open-block state while walking lines in with_includes and skip #include lines inside a block. Test: Main.sfz with the commented-out include of a.sfz and a live one of b.sfz, one region each: 1 zone, not 2 (fails today).

### - [x] 1039. An SFZ #include whose file name uses a #define'd variable ($NAME) is never found (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 09:09 UTC. with_includes collects #define lines as it walks (parse's limits: 256 of them, values up to 4 KB, longest name first) and puts them into an include's name before the backslash fix and the plain-path check; a name that grows past 4 KB that way counts as unreadable
- **To verify:** sfz::tests::an_include_named_with_a_define_is_found (#define $D sub then #include "$D/r.sfz": 1 zone); with the substitution taken out it fails - tried 2026-12-24; full suite 1144

`src/sfz.rs:369`: Includes are expanded in with_includes before parse() collects and applies #define values, so `#define $DIR Piano` then `#include "$DIR/regions.sfz"` looks for a literal `$DIR/regions.sfz`, which doesn't exist: the include is skipped and the instrument loads as 'no samples in it' or with regions missing.

**Fix:** Collect #define lines while walking in with_includes (longest name first, with parse()'s limits) and substitute them into the include name before the plain-path check. Test: `#define $D sub` then `#include "$D/r.sfz"` with a region in sub/r.sfz loads 1 zone (fails today).

### - [x] 1041. On Linux, a mimeinfo.cache that can't be read as UTF-8 (or at all) is replaced by one holding only AbleCraft's line, wiping every other program's file associations (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 08:20 UTC, commit `b103adb4` (Cycle 13 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 09:28 UTC. register() reads mimeinfo.cache as bytes: not there - made; there but unreadable (any error other than NotFound) - left alone; and cache_with_ablecraft edits it as bytes, so a line another tool wrote that isn't UTF-8 is kept byte for byte (lines split as str::lines did, a \\r before \\n left out, as before)
- **To verify:** desktop::atomic_tests::a_mime_cache_line_that_isnt_utf8_is_kept (a cache holding text/plain=g\\xffedit.desktop; keeps that line and gets AbleCraft's); with the old read_to_string(..).unwrap_or_default() it fails, only AbleCraft's line left - tried 2026-12-24; the other desktop tests and the full suite pass (1147)

`src/desktop.rs:135`: register() reads ~/.local/share/applications/mimeinfo.cache with `read_to_string(..).unwrap_or_default()`: a non-UTF-8 byte from another tool, or any read failure, makes the old content empty, and `put()` replaces the shared file with only AbleCraft's line. Every other program's per-user defaults are gone until update-desktop-database runs again (register runs it only when the .desktop entry changed).

**Fix:** On a read error other than NotFound leave the cache alone (or edit it as bytes, keeping non-UTF-8 lines). Test: a mimeinfo.cache holding `text/plain=g\xffedit.desktop;` keeps that line after register() (overwritten today).
