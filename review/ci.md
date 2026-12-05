# Code review findings: CI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`REVIEW.md`](../REVIEW.md).

### - [x] 4. CI never ran the tests (Medium)

- **Status:** Verified
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Fixed:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Verified:** 2026-12-03 02:51 UTC, first Review run: all tests pass (commit `044252c`)

The workflows built the packages but never ran `cargo test`, so the 322 tests (golden devices,
export formats, codecs, the stress tests) only ran when someone remembered to.

**Fix:** the Review workflow has a `tests` job running `cargo test --release --offline --locked`,
as `docs/CRAFT-LIBS-REFACTOR.md` describes for Linux. It now runs on every branch.

### - [ ] 14. The review report points to a full list that does not exist (Low)

- **Status:** Open
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present at `.github/review-report.py:117` (part 8)

`.github/review-report.py:116`: when the issue body limit is reached, the report says "... and N
more (full list in the run's `review-report` artifact)". But the artifact is the same cut-off
`review-report.md`: the extra items are dropped before anything is printed.

**Fix:** write the full list to a second file and upload that as the artifact as well, or change
the message to say the list was cut.

### - [ ] 15. A failure before the build shows "No such file" instead of the real error (Low)

- **Status:** Open
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present in all three "Show the build errors" steps (part 8)

`.github/workflows/build.yml`, the "Show the build errors" steps (macOS, Linux and Windows): they
run on any `failure()`, but `build.log` only exists once the build step has started. If checkout,
the Rust install or the cache step fails, the annotation reads
`grep: build.log: No such file or directory` and hides the real error.

**Fix:** give the build steps an `id: build` and run the error step only with
`if: failure() && steps.build.outcome == 'failure'`, or start it with `[ -f build.log ] || exit 0`.

### - [ ] 99. A branch name with a quote can overwrite or close another branch's fix list (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/review.yml:62`: the issue title, which holds the branch name, is pasted into the
`--jq` filter and the search string. Git allows `"` in branch names: a branch named `a" or "b` makes
the filter always true, so the first issue found (main's, say) gets this branch's report as its
body; on delete (`:107`) it gets closed. No branch name reaches a shell command directly; it comes
in through `env:`, which is right.

**Fix:** compare against an environment variable in jq,
`--jq 'map(select(.title == env.TITLE))[0].number // empty'` with `TITLE` exported, and leave the
quotes out of the search.

### - [ ] 101. If clippy cannot run, the fix list says "0 findings" (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/review.yml:43`: `cargo clippy ... > clippy.json || true` hides the exit code, and
`review-report.py` reads a file with no compiler messages as a clean result. An out-of-date
`Cargo.lock` or a missing vendored crate makes clippy fail, and the branch's issue is rewritten to
say there is nothing to fix.

**Fix:** keep clippy's exit status, and fail the step (or write "clippy did not run") when it fails
and `clippy.json` has no compiler messages.

### - [ ] 106. Two quick pushes to a new branch can make two fix-list issues (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/review.yml:61`: the lookup uses GitHub's issue search, which can lag behind a
new issue and returns 30 results at most, so a second run soon after the first creates a second
issue with the same title.

**Fix:** label the issues and list them by label (`gh issue list --label ... --state all
--limit 1000`), then match the exact title.

### - [ ] 108. A cut-off report keeps empty lint headings (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/review-report.py:107`: a lint's heading is added before the length check, so when the
limit is reached the last kinds show as headings with nothing under them; the count also leaves
out one newline per line (about 400 characters). Related to #14.

**Fix:** add a heading only when its first item fits, and count `len(line) + 1`.

### - [ ] 109. The fix-list issue never says whether the tests passed (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/review-report.py:86`: this file says the issue covers "the test run", but the tests are a
separate job whose result never reaches the report. A branch with failing tests has an issue that
looks fine.

**Fix:** make the issue step wait for `tests` and pass its result into the report, or change this
file's description of the issue.

### - [ ] 308. The review workflow can miss its fix-list issue and open a duplicate (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`.github/workflows/review.yml:61`: `gh issue list --search` returns 30 results by default, and the phrase search for one branch also matches branches whose names start with it; the legacy lookup (`:67`) and close-branch-list (`:106`) are the same. Past 30 such issues, a second "fix list (main)" is created.

**Fix:** pass `--limit 1000` (or page), or keep the issue number per branch in a label or hidden marker.

### - [ ] 309. Third-party actions are pinned to movable tags (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`.github/workflows/review.yml:39` and `build.yml:25`–`26`, `:50`, `:57`, `:78`–`79`: `taiki-e/install-action`, `dtolnay/rust-toolchain` and `Swatinem/rust-cache` run by tag with a write-scoped token (`issues: write`, and the build jobs' artifacts that become the release). A moved tag runs someone else's code there.

**Fix:** pin them to full commit SHAs and let Dependabot update them.

### - [ ] 429. Build scripts of vendored crates can read a token that can write issues (Medium)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`.github/workflows/review.yml:19`: the workflow-level `issues: write` also applies to the `tests` job, and `actions/checkout` keeps the token in `.git/config`, where every build.rs and proc-macro of the ~600 vendored crates can read it during clippy and `cargo test`; build.yml's jobs have the repository's default permissions (see #105). A crate update with a hostile build script could create, edit or close issues.

**Fix:** put `issues: write` on the `review` job only, give `tests` `contents: read`, and set `persist-credentials: false` on every checkout followed by a cargo build.

### - [ ] 430. A push to main can cancel main's own release halfway through its upload (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`.github/workflows/build.yml:8`: the single `build` concurrency group with cancel-in-progress also cancels the release job while `gh release create` or `gh release upload --clobber` runs, leaving a draft release or a tag with only some files that nothing cleans up. #105 is about other branches cancelling main; this is main against main.

**Fix:** give the release job its own concurrency group with `cancel-in-progress: false`, or cancel only the build jobs.

### - [ ] 431. Builds and the clippy report change with every new Rust release (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`.github/workflows/build.yml:25`: every job uses `dtolnay/rust-toolchain@stable` (also `review.yml:29`) and there is no rust-toolchain.toml, so a new stable release can fail all three builds or add dozens of lints to the fix list overnight with no change in the code.

**Fix:** pin the version in a rust-toolchain.toml (with clippy) and use it in the workflows.

### - [ ] 434. Deleting a tag can cancel the review run of a branch with the same name (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`.github/workflows/review.yml:16`: the concurrency group of a `delete` event uses `github.event.ref` without `ref_type`, so deleting tag `v0.3.0` joins `review-v0.3.0` and cancels a branch `v0.3.0`'s clippy, test and fix-list run.

**Fix:** add the ref type to the group, or skip tag deletes at the trigger.
