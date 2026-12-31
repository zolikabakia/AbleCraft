# Code review findings: Files

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(53).md`](../ISSUES(53).md).

### - [x] 1356. On Windows, opening a Set from Explorer while the program runs may leave its window behind the others (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-31 (separate reviewer), unproven:** By reading, the launch lets the process serving the pipe come to the front before it hands the Set over, and `single::tests::the_running_copy_may_come_to_the_front` fails without that call. It shows only that the right is asked for, for the right process: whether the window really comes forward needs the try-out (Explorer over a running AbleCraft, double-click a Set).
- **Found:** 2026-12-31 00:34 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:28 UTC. The launch that hands a Set over first lets the process serving the pipe come to the front; not when it only asks, nor for another user's
- **To verify:** `single::tests::the_running_copy_may_come_to_the_front` (that it is asked for, for the right process); whether the window comes forward: `docs/TRY-OUTS.md`

`src/single.rs:465`: The second launch hands the path over without giving the running copy the right to come to the front; `AllowSetForegroundWindow` is called nowhere in `src` or craft-libs. Example: The program is open behind Explorer and the user double-clicks a Set. The Set loads, but Windows refuses the background process's focus request, so only the taskbar button flashes and it looks as if nothing happened.

**Fix:** Call it with the pipe server's process id before handing over (check by trying it).

### - [ ] 1498. Stems are thrown away when Collect All and Save is used while they are being separated: the clip is matched by its sample's path too, which Collect All changes (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)

`src/stemrun.rs:198`: Example: Separate Stems on a clip whose sample lies outside the Set's folder, then Collect All and Save while it works. At the end it says 'the clip is no longer there', though it is, and the finished stems are deleted. Seen in a throwaway check.

**Fix:** Match the clip by its id and the sample's data (or file name), not its path.

### - [ ] 1499. When the track was frozen while its stems were separated, the message says the clip is no longer there instead of that the track was frozen: a frozen track holds its render, so the clip isn't found first (Low)

- **Status:** Open
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)

`src/stemrun.rs:204`: Example: Separate Stems, then Freeze the track before it is done: 'The stems of mix weren't put in: the clip is no longer there'. Seen in a throwaway check.

**Fix:** Look for the clip in the tracks' frozen originals too, and give the frozen message then.

### - [ ] 1500. The Feature Showcase demo's drum kit points at samples in the author's own user folder, so on every other computer its drums are missing (High)

- **Status:** Open
- **Found:** 2026-12-31 08:13 UTC, commit `fd6bda36` (Cycle 17 validation)

`demo/AbleCraft Feature Showcase.ablecraft:1`: The paths start with C:\Users\BKSN\AppData\Roaming\AbleCraft\Core Library, which also shows a user name in a public file. Example: Someone downloads AbleCraft and opens the Feature Showcase: the 808 kit is silent and its samples are named as missing.

**Fix:** Have the maker of the demo collect the kit's samples beside the Set (demo/Samples) or name Core Library sounds without the user's folder, make the committed demo again, and test that no file of the project holds a path in a user folder and that the demo opens with every sample from another folder. Look at the demo that --make-demo and Load Demo give too.
