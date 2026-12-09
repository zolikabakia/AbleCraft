# Code review findings: CI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 14. The review report points to a full list that does not exist (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present at `.github/review-report.py:117` (part 8)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. When the report is cut to fit the issue, the whole list goes to review-report-full.md, uploaded in the same artifact, and the note names it.

`.github/review-report.py:116`: when the issue body limit is reached, the report says "... and N
more (full list in the run's `review-report` artifact)". But the artifact is the same cut-off
`review-report.md`: the extra items are dropped before anything is printed.

**Fix:** write the full list to a second file and upload that as the artifact as well, or change
the message to say the list was cut.

### - [x] 15. A failure before the build shows "No such file" instead of the real error (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, still present in all three "Show the build errors" steps (part 8)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The build steps have id: build and the error steps run only when that step failed, not on a failure before it.

`.github/workflows/build.yml`, the "Show the build errors" steps (macOS, Linux and Windows): they
run on any `failure()`, but `build.log` only exists once the build step has started. If checkout,
the Rust install or the cache step fails, the annotation reads
`grep: build.log: No such file or directory` and hides the real error.

**Fix:** give the build steps an `id: build` and run the error step only with
`if: failure() && steps.build.outcome == 'failure'`, or start it with `[ -f build.log ] || exit 0`.

### - [x] 99. A branch name with a quote can overwrite or close another branch's fix list (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The fix-list issue is found by comparing titles to an environment variable in jq (env.TITLE), with no title pasted into a filter or a search.

`.github/workflows/review.yml:62`: the issue title, which holds the branch name, is pasted into the
`--jq` filter and the search string. Git allows `"` in branch names: a branch named `a" or "b` makes
the filter always true, so the first issue found (main's, say) gets this branch's report as its
body; on delete (`:107`) it gets closed. No branch name reaches a shell command directly; it comes
in through `env:`, which is right.

**Fix:** compare against an environment variable in jq,
`--jq 'map(select(.title == env.TITLE))[0].number // empty'` with `TITLE` exported, and leave the
quotes out of the search.

### - [x] 101. If clippy cannot run, the fix list says "0 findings" (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. Clippy's exit status is kept (clippy.status, CLIPPY_STATUS): when it failed and its output has no compiler messages, the report says clippy did not run, not 0 findings.

`.github/workflows/review.yml:43`: `cargo clippy ... > clippy.json || true` hides the exit code, and
`review-report.py` reads a file with no compiler messages as a clean result. An out-of-date
`Cargo.lock` or a missing vendored crate makes clippy fail, and the branch's issue is rewritten to
say there is nothing to fix.

**Fix:** keep clippy's exit status, and fail the step (or write "clippy did not run") when it fails
and `clippy.json` has no compiler messages.

### - [x] 106. Two quick pushes to a new branch can make two fix-list issues (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. Fix-list issues carry a fix-list label and are found by it among up to 1000 issues (gh label create, --label, --limit 1000), not by the search that lagged behind a new issue.

`.github/workflows/review.yml:61`: the lookup uses GitHub's issue search, which can lag behind a
new issue and returns 30 results at most, so a second run soon after the first creates a second
issue with the same title.

**Fix:** label the issues and list them by label (`gh issue list --label ... --state all
--limit 1000`), then match the exact title.

### - [x] 108. A cut-off report keeps empty lint headings (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. A kind's heading is added only with its first item that fits, and each line is counted with its newline.

`.github/review-report.py:107`: a lint's heading is added before the length check, so when the
limit is reached the last kinds show as headings with nothing under them; the count also leaves
out one newline per line (about 400 characters). Related to #14.

**Fix:** add a heading only when its first item fits, and count `len(line) + 1`.

### - [x] 109. The fix-list issue never says whether the tests passed (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The descriptions say what the issue holds: the lints and the audit; the tests' result is on the run's page (ISSUES.md, review.yml, review-report.py).

`.github/review-report.py:86`: this file says the issue covers "the test run", but the tests are a
separate job whose result never reaches the report. A branch with failing tests has an issue that
looks fine.

**Fix:** make the issue step wait for `tests` and pass its result into the report, or change this
file's description of the issue.

### - [x] 308. The review workflow can miss its fix-list issue and open a duplicate (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. Every lookup lists up to 1000 issues and matches the whole title; the legacy and close-branch-list lookups too.

`.github/workflows/review.yml:61`: `gh issue list --search` returns 30 results by default, and the phrase search for one branch also matches branches whose names start with it; the legacy lookup (`:67`) and close-branch-list (`:106`) are the same. Past 30 such issues, a second "fix list (main)" is created.

**Fix:** pass `--limit 1000` (or page), or keep the issue number per branch in a label or hidden marker.

### - [x] 309. Third-party actions are pinned to movable tags (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-08 19:53 UTC, on top of commit `d57bb02`. Every third-party action in both workflows is pinned to a full commit SHA, its tag in a comment (checkout, upload-artifact, download-artifact, rust-cache, install-action, rust-toolchain); .github/dependabot.yml proposes updates weekly.

`.github/workflows/review.yml:39` and `build.yml:25`–`26`, `:50`, `:57`, `:78`–`79`: `taiki-e/install-action`, `dtolnay/rust-toolchain` and `Swatinem/rust-cache` run by tag with a write-scoped token (`issues: write`, and the build jobs' artifacts that become the release). A moved tag runs someone else's code there.

**Fix:** pin them to full commit SHAs and let Dependabot update them.

### - [x] 429. Build scripts of vendored crates can read a token that can write issues (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. issues: write only on the review and close-branch-list jobs; every checkout followed by a cargo build or test sets persist-credentials: false, so no token is left in .git/config for build scripts to read.

`.github/workflows/review.yml:19`: the workflow-level `issues: write` also applies to the `tests` job, and `actions/checkout` keeps the token in `.git/config`, where every build.rs and proc-macro of the ~600 vendored crates can read it during clippy and `cargo test`; build.yml's jobs have the repository's default permissions (see #105). A crate update with a hostile build script could create, edit or close issues.

**Fix:** put `issues: write` on the `review` job only, give `tests` `contents: read`, and set `persist-credentials: false` on every checkout followed by a cargo build.

### - [x] 430. A push to main can cancel main's own release halfway through its upload (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The release job has its own group, release-<ref>, with cancel-in-progress off: a newer run's release waits instead of cutting an upload short.

`.github/workflows/build.yml:8`: the single `build` concurrency group with cancel-in-progress also cancels the release job while `gh release create` or `gh release upload --clobber` runs, leaving a draft release or a tag with only some files that nothing cleans up. #105 is about other branches cancelling main; this is main against main.

**Fix:** give the release job its own concurrency group with `cancel-in-progress: false`, or cancel only the build jobs.

### - [x] 431. Builds and the clippy report change with every new Rust release (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 19:53 UTC, on top of commit `d57bb02`. Every job installs Rust 1.99.1 by name (dtolnay/rust-toolchain with toolchain: 1.99.1, clippy where needed), so a new stable release no longer changes the builds or the lint list overnight. Local builds are untouched (no rust-toolchain.toml, which would make an offline build download a toolchain).

`.github/workflows/build.yml:25`: every job uses `dtolnay/rust-toolchain@stable` (also `review.yml:29`) and there is no rust-toolchain.toml, so a new stable release can fail all three builds or add dozens of lints to the fix list overnight with no change in the code.

**Fix:** pin the version in a rust-toolchain.toml (with clippy) and use it in the workflows.

### - [x] 434. Deleting a tag can cancel the review run of a branch with the same name (Low)

- **Status:** Fixed in part, see #565
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The review workflow's group for a delete event names the ref type with the ref, so a deleted tag never joins a branch of the same name.
- **Note:** 2026-12-09 08:07 UTC. Deleting a branch can still cancel another branch's review, since push groups have no prefix: see #565.

`.github/workflows/review.yml:16`: the concurrency group of a `delete` event uses `github.event.ref` without `ref_type`, so deleting tag `v0.3.0` joins `review-v0.3.0` and cancels a branch `v0.3.0`'s clippy, test and fix-list run.

**Fix:** add the ref type to the group, or skip tag deletes at the trigger.

### - [x] 564. Once the review report is cut, the full report gets a heading above every item (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 17:45 UTC, on top of commit `289c039`. review-report.py keeps the full report's last heading apart from the cut report's. Tried with 2,000 made-up findings over the limit: the full report has one heading per kind (2), not one per line.

`.github/review-report.py:122` decides whether to add a heading by comparing with `cur`, which changes only when an item fits the cut report (line 132), so every item of a lint kind that never fit gets its own `### kind` heading in `full`. With 2,000 `clippy::needless_return` findings past the 60,000-character limit, review-report-full.md shows that heading above each of the 2,000 lines.

**Fix:** Keep a separate `cur_full` for `full`, and use `cur` only for `body`.

### - [x] 565. Deleting a branch can cancel another branch's review run (#434's fix covers only tags) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 17:45 UTC, on top of commit `289c039`. The review workflow's concurrency groups have a prefix per kind (delete- or run-), so a deleted branch can never cancel another branch's review. Needs a CI run.

`.github/workflows/review.yml:18`: a delete event's concurrency group is `review-<ref_type>-<ref>` and a push's is `review-<branch name>`, so the two can be the same string: with `branch-x` being reviewed (group `review-branch-x`), deleting a branch named `x` also gives `review-branch-x`, and `cancel-in-progress: true` cancels `branch-x`'s review, so its fix-list issue isn't updated.

**Fix:** Give the push and dispatch groups a prefix too (for example `format('push-{0}', github.ref_name)`), so the two kinds can never match.
