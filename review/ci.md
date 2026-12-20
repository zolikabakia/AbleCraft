# Code review findings: CI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(118).md`](../ISSUES(118).md).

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

### - [x] 308. The review workflow can miss its fix-list issue and open a duplicate (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. Every lookup lists up to 1000 issues and matches the whole title; the legacy and close-branch-list lookups too.
- **Note:** 2026-12-12 UTC. Half verified by a try-out: the workflow's `find_issue`, run against the repository, finds `review-fixes` as #3 alone where the old phrase search gives #3 and #9 (`review-fixes-pass`), and every other branch's list by its whole title. The other half, a list found past the 30th issue, can't be shown yet: the repository has 22 fix-list issues.
- **Note:** 2026-12-15 UTC. Since then, about 40 Review runs on main updated the same issue #1 and opened no duplicate; still 22 fix-list issues, so the past-30 half still can't be shown.

`.github/workflows/review.yml:61`: `gh issue list --search` returns 30 results by default, and the phrase search for one branch also matches branches whose names start with it; the legacy lookup (`:67`) and close-branch-list (`:106`) are the same. Past 30 such issues, a second "fix list (main)" is created.

**Fix:** pass `--limit 1000` (or page), or keep the issue number per branch in a label or hidden marker.

### - [x] 430. A push to main can cancel main's own release halfway through its upload (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The release job has its own group, release-<ref>, with cancel-in-progress off: a newer run's release waits instead of cutting an upload short.

`.github/workflows/build.yml:8`: the single `build` concurrency group with cancel-in-progress also cancels the release job while `gh release create` or `gh release upload --clobber` runs, leaving a draft release or a tag with only some files that nothing cleans up. #105 is about other branches cancelling main; this is main against main.

**Fix:** give the release job its own concurrency group with `cancel-in-progress: false`, or cancel only the build jobs.

### - [x] 434. Deleting a tag can cancel the review run of a branch with the same name (Low)

- **Status:** Fixed in part, see #565
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The review workflow's group for a delete event names the ref type with the ref, so a deleted tag never joins a branch of the same name.
- **Note:** 2026-12-09 08:07 UTC. Deleting a branch can still cancel another branch's review, since push groups have no prefix: see #565.

`.github/workflows/review.yml:16`: the concurrency group of a `delete` event uses `github.event.ref` without `ref_type`, so deleting tag `v0.3.0` joins `review-v0.3.0` and cancels a branch `v0.3.0`'s clippy, test and fix-list run.

**Fix:** add the ref type to the group, or skip tag deletes at the trigger.

### - [x] 565. Deleting a branch can cancel another branch's review run (#434's fix covers only tags) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 17:45 UTC, on top of commit `289c039`. The review workflow's concurrency groups have a prefix per kind (delete- or run-), so a deleted branch can never cancel another branch's review. Needs a CI run.

`.github/workflows/review.yml:18`: a delete event's concurrency group is `review-<ref_type>-<ref>` and a push's is `review-<branch name>`, so the two can be the same string: with `branch-x` being reviewed (group `review-branch-x`), deleting a branch named `x` also gives `review-branch-x`, and `cancel-in-progress: true` cancels `branch-x`'s review, so its fix-list issue isn't updated.

**Fix:** Give the push and dispatch groups a prefix too (for example `format('push-{0}', github.ref_name)`), so the two kinds can never match.

### - [x] 634. Re-running an older main run can publish an older commit as the Latest release (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:46 UTC, commit `715c493` (medium review of part 8)
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The release is marked Latest only while its commit is still the branch's newest (gh api commits/<branch>); otherwise --latest=false. Needs a CI run to verify.
- **Note:** 2026-12-15 UTC. Every release since the fix was published while its commit was main's newest, and is (or was) Latest in turn: the case the fix is for - an older run re-run - hasn't happened. Verifying it means re-running an old main run, which publishes a release for an old commit: to do only with the person's go-ahead.

`.github/workflows/build.yml:199`: when the tag doesn't exist yet, `gh release create ... --latest` runs unconditionally. A push of commit B cancels A's build (cancel-in-progress), so A has no release; a later 'Re-run jobs' on A creates v<V>-A marked Latest over B's. Example: push A, then B quickly; B is released as Latest; re-running A's workflow marks the older A as Latest and the download page offers outdated builds.

**Fix:** drop `--latest` (GitHub then picks by date and version), or mark it Latest only when `GITHUB_SHA` is still the head of main.

### - [x] 691. The fix list reports '0 lint findings' when clippy failed only in vendored code (#101 again) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-20 17:13 UTC, on top of commit 6d578407. .github/review-report.py: with a non-zero CLIPPY_STATUS and no error kept in this project's own code (errors only in vendored code, or with no place), the report says clippy failed with its status, not a lint count
- **To verify:** packaging_tests::a_clippy_that_failed_outside_the_code_is_not_called_clean (runs the script with Python on a vendored-only error and status 101; fails on the old script, which said 0 lint findings)

`.github/review-report.py:95`: `ran` is True whenever clippy.json holds any compiler-message line, but errors from vendor/ files, absolute paths or with no primary span are dropped from `items`, so a non-zero CLIPPY_STATUS with only those errors reads as clean. Example: after a toolchain bump a vendored crate stops compiling, clippy exits 101, and the issue says '**0 lint findings** (0 errors)' though the project's own code was never linted.

**Fix:** When the status isn't 0 and no kept item is an error, say clippy failed (with the status) instead of giving a count.

### - [x] 693. Re-running an older Build run on main cancels the newest commit's build, so that commit gets no release (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-20 17:13 UTC, on top of commit 6d578407, with #691. The Build workflow's build and test jobs take the run's own id into their concurrency group when the run isn't a first-attempt push (a re-run, or a run by hand), so it never cancels a newer push's jobs, nor is cancelled by them
- **To verify:** packaging_tests::a_re_run_never_cancels_a_newer_build (fails on the old workflow); on GitHub, re-running an older run's jobs while a newer push builds leaves the newer one running

`.github/workflows/build.yml:16`: The build jobs' concurrency groups (lines 16, 62, 108, 147) are keyed only on ref, platform and arch with cancel-in-progress, so any run on main cancels whatever runs in the group, newer or older (#634 covers which release becomes Latest, not this). Example: commit B builds while A's failed jobs are re-run; A's macos job cancels B's, B's release is skipped, and Latest stays on an older release until the next push.

**Fix:** Cancel only for newer pushes, e.g. add github.run_id or sha to the groups for workflow_dispatch and re-runs (github.run_attempt > 1), or don't cancel builds on main.

### - [x] 732. The tests run only on Linux, so a release can go out broken on Windows or either Mac (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:10 UTC, commit `156ab2cb` (medium review of part 8, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 13:32 UTC, on top of commit `f0647afa` (`402d4055`, `da7b3806`, `e7a78bf0`). The Build workflow's `tests` job is a matrix over ubuntu-24.04, ubuntu-22.04 (the image the Linux binary is built on), windows-latest, macos-15 and macos-15-intel; each runs clippy with warnings as errors, then the whole suite, and `release` waits for all of them. The first runs found three test problems on macOS, fixed in the tests: the Delete entry's key written as on macOS (from `commands::keys`), one piece of memory on a thread's first reverb swap on macOS, a golden device 2.06e-4 off on arm64 (5e-4 allowed there only), and a Cycle Blend timing on the slow Intel runner (now checked by the thread it ran on).
- **To verify:** CI run 50625192458 (commit `18554c61`): tests passed on all five runners, every build passed and the release was made. A check of the proof: a later run whose tests fail on one system makes no release.

`.github/workflows/build.yml:150`: The `tests` job (and Review's tests and clippy) run only on ubuntu-24.04, so the `cfg(windows)` / `cfg(target_os = "macos")` code (src/single.rs, files.rs, plugins.rs, glkeep.rs, app.rs, main.rs) is never compiled under test, and the Linux tests don't use the Ubuntu 22.04 setup that builds the shipped binary. High because the person asked (2026-12-20) that every platform be truly supported. Example: a change breaks the Windows named-pipe hand-over in src/single.rs with a failing test: the Linux tests pass and `release` publishes Windows and macOS builds marked Latest, though the workflow says a commit whose tests fail is never released (#98).

**Fix:** Make `tests` a matrix over windows-latest, macos-15 and macos-15-intel (plus the 22.04 build image), keep `release` waiting on all of them, and run clippy per target.

### - [x] 734. A release can come out without the manual PDF its notes promise (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-20 11:10 UTC, commit `156ab2cb` (medium review of part 8, files as they stand, asked for one part at a time)
- **Fixed:** 2026-12-20 19:07 UTC, on top of commit 407e6b3d. tools/package-appimage.sh fails when the manual PDF can't be written and REQUIRE_MANUAL is set, and the Build workflow's Linux job sets REQUIRE_MANUAL=1 (as REQUIRE_INSTALLER does for the Windows setup), so a release never comes out without the PDF its notes promise
- **To verify:** packaging_tests::a_release_needs_its_manual (fails on the old script and workflow); the Linux build job still passing with the PDF made

`tools/package-appimage.sh:146`: If `--docs` fails on the headless Ubuntu runner the script only prints a warning, and upload-artifact's `if-no-files-found: error` is checked across all three patterns together, so the missing PDF goes unnoticed. Example: `ablecraft --docs` exits non-zero in CI: the Linux job stays green and the release notes say 'The manual is the PDF' with no PDF attached.

**Fix:** Make a missing PDF fatal when a release needs it (a `REQUIRE_MANUAL=1` set in build.yml, like `REQUIRE_INSTALLER` for #561), or upload the PDF as its own artifact with `if-no-files-found: error`.
