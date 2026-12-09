# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.
- **Re-checked:** 2026-12-04 18:59 UTC: again for commits `f9c1368` and `d4ce62c`; the person asked by name ("push the updates to main"), so still by design.

`ISSUES.md` (then `REVIEW.md`) rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [x] 481. `stems::separate`'s doc comment sits on `MAX_SECS` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-07 01:31 UTC, commit `d1496dd` (verifying the fixes, on the uncommitted tree)
- **Fixed:** 2026-12-07 15:42 UTC, on top of commit `4c07b09`. `stems::separate`'s doc comment is back on it; `MAX_SECS` has its own.

`src/stems.rs:74`: the fix for #43 put `MAX_SECS` and `fits` between `separate` and its doc comment, so "Splits a mix (one or two channels at `sr`) into vocals, drums, bass and other..." now opens `MAX_SECS`'s doc and `separate` has none (the same slip as #339 and #351).

**Fix:** move those two lines down to just above `pub fn separate`.

### - [x] 145. The `TUNE` table is written but never read (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 4)
- **Fixed:** 2026-12-05 20:24 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/inst.rs:104`: `set_tuning_table` fills `TUNE` every time the Set changes, but `mtof` reads
`soundcraft_dsp::tune_cents`; and `mtof`'s doc comment sits above `fexp`. No audible fault, but
misleading.

**Fix:** remove `TUNE` and `set_tuning_table` (and its call at `src/engine.rs:2084`), and move the
comment to `mtof`.

### - [x] 243. A settings doc comment sits on the wrong field (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)
- **Fixed:** 2026-12-05 20:24 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/prefs.rs:59`: the "Appearance trims" comment about brightness and saturation is above `default_midi_track`; `brightness` and `saturation` have none.

**Fix:** move those lines down to `brightness`.

### - [x] 339. `remap_track`'s doc comment starts with another function's text (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). The orphaned lines moved onto `delete_time_in`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/model.rs:2899`: `remap_track` was put between `delete_time_in`'s orphaned comment ("`[a, a+len)` taken out of one track's timeline ... the gap closed.") and its own doc, so rustdoc and hovers show both.

**Fix:** move the orphaned two lines onto `delete_time_in` (`src/model.rs` near 2941).

### - [x] 351. `run_effect`'s doc comment sits on `fault` (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)
- **Fixed:** 2026-12-04 15:43 UTC, on top of commit `f9c1368` (not yet committed). `run_effect`'s doc comment moved back onto it.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/engine.rs:4472`: the new `fault` function was put below `run_effect`'s doc comment ("Runs an audio effect on `buf` - unless it is resting..."), so that text joins `fault`'s own and `run_effect` has none. The same slip as #339.

**Fix:** move lines 4472-4475 down to just above `fn run_effect`.

### - [x] 359. `run_devices`' doc comment starts with a stray line about rack chains (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 18:59 UTC, commit `d4ce62c` (review of the fixes in commit `d4ce62c`)
- **Fixed:** 2026-12-05 20:24 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/engine.rs:4253`: "/// A rack's chain while it plays: its devices, its mix, and its own buffer." sits above `run_devices`' description, so rustdoc and hovers show it as the function's first sentence. The same slip as #339 and #351.

**Fix:** move the line to the rack-chain struct it describes, or delete it.

### - [x] 399. Four doc comments sit on the wrong item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 13:13 UTC, commit `db0b913` (targeted review of instruments and effects: `inst`, `inst/duo`, `grain`, `fx`–`fx5`, `fx_sweep`, `cycleblend`, `convo`)
- **Fixed:** 2026-12-05 20:24 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/inst.rs:113`: `mtof`'s doc line opens `fexp`'s doc; `src/fx4.rs:403`: `lfo_shape`'s doc opens `hash_unit`'s; `src/fx.rs:870`: the MIDI Monitor's doc sits on `MCC_PARAMS` (CC Control); `src/fx.rs:1507`: `effects()`'s doc sits on `instruments()`. Editor hovers show the wrong text (the same kind of problem as #243, #351 and #359).

**Fix:** move each line to the item it describes.

### - [x] 449. Three doc comments about the command catalog are out of date (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 20:24 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/command_run.rs:7`–9 says "four keys" but lists five; `src/commands.rs:8`–10 says dispatching through the keymap is "the next step", though `command_run.rs` does it; the comment at `src/command_run.rs:374` says those keys "are not commands here" and then asserts Ctrl+Shift+Z is Redo.

**Fix:** update the three comments.

### - [x] 450. The plug-in shutdown comment in `main.rs` sits above the graphics fallback (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-05 20:24 UTC, on top of commit `20a6dd8` (rounds 96-97 of `docs/CRAFT-LIBS-REFACTOR.md`); a text or comment change, checked only by reading the diff, so not yet verified.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

`src/main.rs:305`: the comment about the borrowed AudioCraft pattern and DLL detach is above the DirectX/OpenGL fallback block, not above `plugins::shutdown_hosting()` at :323 (like #243 and #351).

**Fix:** move lines 305–308 to just before :323.

### - [x] 467. Four more doc comments sit on the wrong item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-06 00:48 UTC, commit `2ad3cf7` (review of the fix rounds 90-100, `07a31e6..2ad3cf7`)
- **Fixed:** 2026-12-07 01:41 UTC, in commit `b0988b6`.
- **Note:** 2026-12-07 UTC. Put back from the verified list: the fix was checked only by reading, which is not a test, CI run or try-out.

The doc of `read_saved` now sits on `CLICK_RHYTHMS` (`src/prefs.rs:404`); `descendants`' doc is on `track_block` (`src/model.rs:2282`); `set_json_of`'s doc is on `take_hosted_states` (`src/app.rs:3776`); the group-copy test's doc is on `every_sample_the_set_uses_is_listed` (`src/model.rs:5014`). Like #339 and #351.

**Fix:** move each doc comment back onto its own item.

### - [ ] 489. `keep_take_room` carries `keep_pool`'s doc comment (Low)

- **Status:** Open
- **Found:** 2026-12-09 06:57 UTC, commit `390eb8a` (medium review of part 1, the audio engine)

`src/engine.rs:1859`: `keep_take_room` starts with `keep_pool`'s doc text ('Starts the worker threads...') before its own, and `keep_pool` has none, so rustdoc and hovers describe `keep_take_room` as starting worker threads.

**Fix:** Move the first three doc lines down onto `keep_pool`.

### - [ ] 490. `Fft::process`'s doc says a short buffer is left as it is, but it is now zeroed (Low)

- **Status:** Open
- **Found:** 2026-12-09 06:57 UTC, commit `390eb8a` (medium review of part 1, the audio engine)

`src/fft.rs:43`: the doc still says 'a shorter buffer is left as it is', but `run` now fills a short buffer with silence (and asserts in debug builds), so a caller who trusts it gets zeros back in release builds.

**Fix:** Say a short buffer is filled with silence.
