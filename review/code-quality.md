# Code review findings: Code quality

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [ ] 9. Clippy findings (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3` (count updated 02:51 UTC, commit `044252c`)

The Review workflow's clippy run finds about 290 lints in the project's own code, all style:
`collapsible_if` 228, `needless_range_loop` 40, `type_complexity` 12, `too_many_arguments` 6 and a few single ones.
The one marked as a likely bug, `approx_constant` at `src/inst.rs:130`, is a false alarm: 0.6931472
is a coefficient of a `2^x` polynomial, not a mistyped `LN_2`; add `#[allow(clippy::approx_constant)]`
with a comment.

The full list with locations is in the issue "Automated review: fix list (main)".
`cargo clippy --fix --allow-dirty` applies the mechanical ones; run the tests after.

### - [ ] 145. The `TUNE` table is written but never read (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:25 UTC, commit `bfb3e93` (second pass of part 4)

`src/inst.rs:104`: `set_tuning_table` fills `TUNE` every time the Set changes, but `mtof` reads
`soundcraft_dsp::tune_cents`; and `mtof`'s doc comment sits above `fexp`. No audible fault, but
misleading.

**Fix:** remove `TUNE` and `set_tuning_table` (and its call at `src/engine.rs:2084`), and move the
comment to `mtof`.

### - [ ] 243. A settings doc comment sits on the wrong field (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:23 UTC, commit `53c9200` (part 3, third pass)

`src/prefs.rs:59`: the "Appearance trims" comment about brightness and saturation is above `default_midi_track`; `brightness` and `saturation` have none.

**Fix:** move those lines down to `brightness`.

### - [ ] 329. The fix commits reached `main` without a pull request (Info)

- **Status:** Open
- **Found:** 2026-12-04 11:50 UTC, commit `7cc2736` (review of the fixes in commit `7cc2736`)
- **Re-checked:** 2026-12-04 12:39 UTC: again for commits `abcd2cd` and `56a9cb3`, which went to `main` by fast-forward. The person again asked by name for the changes to go to `main`, so this is still by design.

`REVIEW.md` rule 8 and CLAUDE.md ask for work on a branch and a pull request. Commits `ead2d30e` to `7cc27361` (the third review round and its fixes) went to `main` by fast-forward, with no merge commit or pull request. The person asked by name on 2026-12-04 for these changes to be pushed to `main`, so this is by design. Nothing to fix; noted so the history is clear.

**Fix:** none needed. Keep using a branch and a pull request unless `main` is asked for by name.

### - [ ] 339. `remap_track`'s doc comment starts with another function's text (Low)

- **Status:** Open
- **Found:** 2026-12-04 12:39 UTC, commit `56a9cb3` (review of the fixes in commit `56a9cb3`)

`src/model.rs:2899`: `remap_track` was put between `delete_time_in`'s orphaned comment ("`[a, a+len)` taken out of one track's timeline ... the gap closed.") and its own doc, so rustdoc and hovers show both.

**Fix:** move the orphaned two lines onto `delete_time_in` (`src/model.rs` near 2941).

### - [ ] 351. `run_effect`'s doc comment sits on `fault` (Low)

- **Status:** Open
- **Found:** 2026-12-04 14:34 UTC, commit `9fdf8f8` (targeted review of `engine.rs` and `als.rs`)

`src/engine.rs:4472`: the new `fault` function was put below `run_effect`'s doc comment ("Runs an audio effect on `buf` - unless it is resting..."), so that text joins `fault`'s own and `run_effect` has none. The same slip as #339.

**Fix:** move lines 4472-4475 down to just above `fn run_effect`.
