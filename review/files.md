# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(66).md`](../ISSUES(66).md).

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

### - [ ] 1747. --export still refuses a Set because of samples or plug-ins on a track that Solo on another track silences (Low)

- **Status:** Open
- **Found:** 2027-01-01 06:11 UTC, commit `59c0a411c` (Cycle 19 validation)

`src/missing.rs:113`: Example: Tried with the release build: the first track soloed, a missing sample on another one. --export --loop ends with 1, 'sample not found', though the file made with --skip-missing is byte for byte the one made without that clip.

**Fix:** In silent_tracks, also take tracks that solo turns off (solo_heard), unless they are a sidechain or input source or have sends that are heard.
