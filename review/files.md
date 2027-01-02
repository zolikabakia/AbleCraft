# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(60).md`](../ISSUES(60).md).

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

### - [x] 1898. Opening a Set while another with the same device ids is open - the Set's own file opened again, or a copy saved under another name - leaves a hosted plug-in playing the patch it had, not the file's (High)

- **Status:** Fixed, not yet verified
- **Validation 2027-01-02 (separate reviewer), broken:** The main part is right and proven: `app::patch_tests::a_set_opened_again_has_the_patch_in_its_file` fails without the plug-ins let go, without the new numbers, without the leaving patches kept and without the windows closed. Try-outs were right for plug-ins on a return and on Main, an assistant's new_set, load_demo and several opens in one message, a Set still open (edit, Undo, Redo, save: no new instance), and missing plug-ins (their patch survives open, save and open, and Undo). But it brings in a loss of the person's sound: src/app.rs `plugins_anew_kept` gives the assistant's Set the lowest patch number the history doesn't use, and Reset to Defaults counts up by one, onto a number the person's own Set has. Shown by real steps: Reset to Defaults and save (the file's patch has number 1), open the file, pick another sound, an assistant's open_set of that file (number 0), Reset to Defaults there (number 1), Undo twice: the person's Set plays the default patch, and a save writes that. Fix: take one more than the highest number used in the history (tried: these steps and all patch tests then pass), and add the steps to the test.
- **Found:** 2027-01-02 10:33 UTC, commit `97067844d` (Validation of the fixes of 2027-01-01 and 02)
- **Fixed:** 2027-01-02 11:04 UTC. A Set that comes in gets plug-ins of its own: those that run with a device id it has too are let go first, with their windows, and made anew from the patches in the file (`App::plugins_anew`, in `replace_song`: File > New, Open, Open Recent, Recover, the demos and templates, a Set handed over from outside). An assistant's new_set, load_demo and open_set leave the Set before in the history: its plug-ins' patches as they were go into its steps, and the new Set's count as other patches (`patch_no`), so Undo and Redo give each Set its own, several opens in a row and frozen tracks too (`plugins_anew_kept`). Looked at every place that puts a Set in place: a script can't (it is refused), a paste or an import gives new ids, and a render makes its own plug-ins. There is no Revert command
- **Fixed again:** 2027-01-02 14:52 UTC. The assistant's Set gets one more than the highest patch number in the history (`App::plugins_anew_kept`), so no Reset to Defaults in it comes to a number the person's Set has. Looked at every place that gives a number: besides this one only Reset to Defaults does, which counts up within one Set and drops what Redo had
- **To verify:** `app::patch_tests::a_set_opened_again_has_the_patch_in_its_file` (Open, a copy under another name, another Set with the same ids, each in a rack and not, saved again after; one saved without a patch; an assistant's open_set twice, Undo and Redo, from a frozen track too), which fails with any part of it taken out; with a real plug-in: docs/TRY-OUTS.md; for the last fix: the same test, with the validation's steps added (reset, save, open, another sound, an assistant's open_set, two resets there, Undo of it all, save): it fails with the lowest free number

`src/app.rs:5112`: `replace_song` hands the new Set to the engine straight away, and the sync reuses a running plug-in by device id, kind and `patch_no`, which is the same in both. Was so before cycle 20. Example: Shown with the stand-in plug-in: a Set saved with patch 'mine', another sound picked in the plug-in, the file opened again: 'another sound' plays, and the next save writes it over the file's own patch. Its latency is that patch's too.

**Fix:** In `replace_song`, sync an empty Set first (or have the engine make every hosted plug-in anew for another Set), and test it with the stand-in: save, pick another patch, open the file again.
