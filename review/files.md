# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(138).md`](../ISSUES(138).md).

### - [x] 1356. On Windows, opening a Set from Explorer while the program runs may leave its window behind the others (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** By reading, the launch lets the process serving the pipe come to the front before it hands the Set over, and `single::tests::the_running_copy_may_come_to_the_front` fails without that call. It shows only that the right is asked for, for the right process: whether the window really comes forward needs the try-out (Explorer over a running AbleCraft, double-click a Set).
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The launch that hands a Set over first lets the process serving the pipe come to the front; not when it only asks, nor for another user's
- **To verify:** `single::tests::the_running_copy_may_come_to_the_front` (that it is asked for, for the right process); whether the window comes forward: `docs/TRY-OUTS.md`

`src/single.rs:465`: The second launch hands the path over without giving the running copy the right to come to the front; `AllowSetForegroundWindow` is called nowhere in `src` or craft-libs. Example: The program is open behind Explorer and the user double-clicks a Set. The Set loads, but Windows refuses the background process's focus request, so only the taskbar button flashes and it looks as if nothing happened.

**Fix:** Call it with the pipe server's process id before handing over (check by trying it).

### - [ ] 1530. The clip envelopes of an unwarped audio clip may run at the wrong speed (Medium)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/als.rs:1536`: `read_clip` turns every other time of an unwarped clip from seconds into beats with `to_beats`, and so does `fades`. `clip_envelopes` gets only `shift` and takes the event times as beats. Example: If Live stores these times in seconds like the clip's other times: an unwarped clip in a 120 BPM Set has a volume fade from 0 s to 4 s. It imports as a fade over 4 beats (2 s), so the clip goes quiet twice as early as in Live.

**Fix:** Check a real Set with an unwarped clip that has a drawn envelope; if its times are in seconds, multiply them by `unwarped_beats(cn, tempo)` before adding `shift`.

**Left as it is (2026-12-31):** nothing here can settle it. A real Live Set with one unwarped audio clip and an envelope drawn on it from 0 to 4 seconds would: `Time` values up to 4 are seconds (then multiply by `unwarped_beats` before adding `shift`), up to 8 at 120 BPM are beats. Asked for in docs/TRY-OUTS.md.

### - [ ] 1531. Samples in older Live files may be looked for in the wrong place, with a false 'network path' refusal on Windows (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:29 UTC, commit `486c0b95` (Cycle 18 medium review)

`src/library.rs:243`: For the old `RelativePathElement` form, `sample_paths` joins the `Dir` values with '/'. An empty `Dir`, which I believe is how older files write 'one folder up', then gives a path starting with '/' or '//'. Example: An old Set refers to a sample by two empty `Dir` elements, then 'Samples', then 'Kick.wav'. The relative path becomes '//Samples/Kick.wav', which `dir.join` takes as a whole path and `is_network_path` calls a network share. The file two folders up is never tried, and the person is told a network path was refused.

**Fix:** Turn an empty `Dir` into '..', after checking an old .als or .adg file.

**Left as it is (2026-12-31):** nothing here can settle it. A Set or preset saved by Live 9 or 10 whose sample lies outside its own folder would: its `RelativePathElement` lines show whether an empty `Dir` means one folder up. Asked for in docs/TRY-OUTS.md.

### - [x] 1747. --export still refuses a Set because of samples or plug-ins on a track that Solo on another track silences (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)
- **Fixed:** 2027-01-01 11:58 UTC. `silent_tracks` also takes tracks and returns another one's Solo turns off, unless another track listens to them or they send to a soloed return. Found beside it and fixed: with every return soloed, or a Set's only one, playing and exporting gave silence, as "all returns heard" was taken for "none soloed" (`Rt::solo`).
- **To verify:** `cli_tests::an_export_misses_nothing_that_is_muted`, `engine::solo_tests::a_soloed_return_plays_alone`

`src/missing.rs:113`: Example: Tried with the release build: the first track soloed, a missing sample on another one. --export --loop ends with 1, 'sample not found', though the file made with --skip-missing is byte for byte the one made without that clip.

**Fix:** In silent_tracks, also take tracks that solo turns off (solo_heard), unless they are a sidechain or input source or have sends that are heard.

### - [x] 1778. A big sample folder added to Places is listed only in part, and nothing says so (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-01 (separate reviewer), partial:** Samples, Drums and the folder itself say it (test `app::files_tests::a_folder_listed_in_part_says_so` fails with each of the three notes taken out), but Instruments and All list .sfz instruments from the same cut listing and say nothing: src/browser.rs:729 (`instrument_rows`) uses `all_lib_items`, and `rows_for` sets no note for "Instruments" and "All". Tried: a Place with 4,010 samples in A and an instrument in Z: it is missing from both lists, with no note. Fix: set LISTED_IN_PART in "Instruments" and "All" too when `places_listed_in_part`, and add both lists to the test.
- **Validation 2027-01-02 (separate reviewer), partial:** The note is worked out for all five lists (test `app::files_tests::a_folder_listed_in_part_says_so` fails with Instruments or All taken out), but it is never shown: src/browser.rs:1902-1908 draws `note` only when the list is empty. Tried on screen with a place of 4,011 samples: Samples, Drums, Instruments, All and the folder itself each scrolled to the end, and with a search that leaves a few rows: no such line; it came only with a search that finds nothing. The test asks `App::listed`, a helper that reads `rows_for`, not what is drawn. Fix: draw the note under the rows too (after the last row in the list, or as a fixed line above the preview strip), and have the test look at what `App::browser` paints.
- **Found:** 2027-01-01 06:31 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-01 08:14 UTC. A folder with more than 4,000 files says so under the list: in Samples, in Drums and in the folder itself
- **Fixed again:** 2027-01-01 10:26 UTC. Second round: Instruments and All say it too
- **Fixed again:** 2027-01-02 09:18 UTC. Third round: the line is drawn under the last row of the list as well, not only in an empty one
- **To verify:** `app::files_tests::a_folder_listed_in_part_says_so`; for the last fix: the same test, with both lists; for the last fix: the same test, which now looks at what the browser draws, scrolled to the end, in each of the five lists

`src/library.rs:1269`: `scan_dir` stops after about 4,000 items, and `places::entries` drops the library's `truncated` flag when a single folder passes 20,000 entries. Example: A Places folder holds 30,000 samples in folders from A to Z: the listing ends after the first 4,000 or so, so the folders late in the alphabet are missing from the browser's lists built on `scan_dir`, with no sign that files were left out.

**Fix:** Have both report that they stopped, show a line such as "only the first 4,000 files are listed" in the browser, and raise the limit if the scan can run in the background.

### - [x] 1881. The SoundFont notice (#1781) looks at the generator lists of the whole file, though only the first preset is loaded (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 10:00 UTC, commit `dc3e59839` (Validation of cycle 20)
- **Fixed:** 2027-01-01 11:58 UTC. With more than one preset in the file both notices say "some zones in this file, maybe of another preset"; with one, as before.
- **To verify:** `sf2::tests::what_the_reader_passes_over_is_said`

`src/sf2.rs:78`: Example: By reading: a General MIDI font whose first preset is a piano: the notice says some of its zones cut each other off, though only its drum presets do.

**Fix:** Look only at the zones of the preset that is loaded, or say 'some zones in this file'.

### - [x] 1887. An SFZ line with very many /* */ comments takes time by the square of its length: `strip_comments` looks for // through the whole rest of the line after each one (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-02 08:24 UTC, commit `cd5dcca1f` (Validation of cycle 20, second round)
- **Fixed:** 2027-01-02 09:18 UTC. Comments are taken out in one pass over the file: one that is opened and closed many times was copied again each time
- **To verify:** `sfz::tests::comments_are_taken_out`, `a_line_of_many_directives_is_read_once`

`src/sfz.rs:113`: Older than this cycle. Example: Measured in `sfz::parse`: 250 KB of short block comments on one line 0.6 s, 1 MB 13 to 15 s. Only a made-up file has this.

**Fix:** One pass over the line.
