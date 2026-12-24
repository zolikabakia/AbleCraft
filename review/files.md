# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(37).md`](../ISSUES(37).md).

### - [x] 1019. An SFZ #include written with backslashes (sub\file.sfz) is not found on Linux and macOS, so the instrument loads there as 'no samples in it' or with regions missing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 05:28 UTC. with_includes turns the #include name's backslashes into slashes (as parse does for sample paths) before making it a path; the plain-path check (no .., no drive, no link out) still applies to the result
- **To verify:** sfz::tests::an_include_written_with_backslashes_is_found (Main.sfz with #include "sub\\r.sfz": 1 zone). On Linux (WSL Fedora, 2026-12-24) it fails without the fix (no samples) and passes with it; CI's Linux and macOS test jobs run it; Windows full suite 1135

`src/sfz.rs:356`: `with_includes` makes the #include name a path with `Path::new(name)` as written; sample paths get `.replace('\\', "/")` in parse, include names don't. On Windows `#include "programs\regions.sfz"` works; on Unix the name is one component holding a literal backslash, so the include is skipped as 'couldn't be read'. Many SFZ libraries are made on Windows and keep their regions in include files (#975).

**Fix:** Normalise the name as sample paths are (`replace('\\', "/")`) before `Path::new`, keeping the plain-path check after it. Test: Main.sfz with `#include "sub\\r.sfz"`, sub/r.sfz holding a region for tone.wav: load() gives 1 zone (fails on Linux and macOS today; CI's runners catch it).

### - [x] 1020. When the only plug-ins are on a track with no clips, Export Portable Set still says 'no track uses a plug-in', then names that track as still needing its plug-in (#1001 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-24 05:30 UTC, commit `184dc5f9` (Cycle 11 medium review (parts 1-8) and duplicate/filler check)
- **Fixed:** 2026-12-24 06:18 UTC. export_portable_to works out chains_not_portable first: with nothing frozen, absent or failed but plug-ins on chains that can't be frozen (returns, Main, groups, tracks without clips) the message says 'froze no track (the plug-ins are on chains that can't be frozen)', then names them; 'no track uses a plug-in' only when none does. New text: that line
- **To verify:** missing::portable_tests::a_portable_export_asks_about_a_track_with_a_plug_in_and_no_clips now runs export_portable_to and reads the message: not 'no track uses a plug-in', but 'froze no track (the plug-ins are on chains that can't be frozen)' and the track's name; with the new branch taken out it fails on the old contradiction - tried 2026-12-24; full suite 1137

`src/missing.rs:430`: #1001's fix added clip-less tracks to `unfreezable`, so they are asked about and named in `still`, but `what` still reads 'no track uses a plug-in' whenever nothing was frozen, absent or failed; #1001's test never reads the closing message. Example: an audio track fed by another with a VST3 on it, Export Anyway: 'no track uses a plug-in; ... Still needs its plug-ins: 2-Audio ...'. A Set whose only plug-in is on Return A or Main gets the same contradiction.

**Fix:** When frozen, absent and failed are empty but chains_not_portable isn't, say e.g. 'froze no track (the plug-ins are on chains that can't be frozen)'; keep 'no track uses a plug-in' for no plug-ins at all. Test: extend the #1001 test to call export_portable_to and assert the status doesn't say 'no track uses a plug-in' (it does today).
