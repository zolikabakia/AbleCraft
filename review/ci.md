# Code review findings: CI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(55).md`](../ISSUES(55).md).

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
- **Fixed:** 2026-12-12 23:30 UTC, on top of commit `ea2e252`. The release is marked Latest only while its commit is still the branch's newest (gh api commits/<branch>); otherwise --latest=false. Needs a CI run to verify.
- **Fixed:** 2026-12-13 00:30 UTC, on top of commit `ea2e252`. The release is marked Latest only while its commit is still the branch's newest (gh api commits/<branch>); otherwise --latest=false. Needs a CI run to verify.
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The release is marked Latest only while its commit is still the branch's newest (gh api commits/<branch>); otherwise --latest=false. Needs a CI run to verify.

`.github/workflows/build.yml:199`: when the tag doesn't exist yet, `gh release create ... --latest` runs unconditionally. A push of commit B cancels A's build (cancel-in-progress), so A has no release; a later 'Re-run jobs' on A creates v<V>-A marked Latest over B's. Example: push A, then B quickly; B is released as Latest; re-running A's workflow marks the older A as Latest and the download page offers outdated builds.

**Fix:** drop `--latest` (GitHub then picks by date and version), or mark it Latest only when `GITHUB_SHA` is still the head of main.

### - [x] 635. The Review run fails on every Dependabot branch (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:46 UTC, commit `715c493` (medium review of part 8)
- **Fixed:** 2026-12-12 23:30 UTC, on top of commit `ea2e252`. The fix-list step is skipped on Dependabot's runs (if: github.actor != 'dependabot[bot]'). Needs a CI run to verify.
- **Fixed:** 2026-12-13 00:30 UTC, on top of commit `ea2e252`. The fix-list step is skipped on Dependabot's runs (if: github.actor != 'dependabot[bot]'). Needs a CI run to verify.
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The fix-list step is skipped on Dependabot's runs (if: github.actor != 'dependabot[bot]'). Needs a CI run to verify.

`.github/workflows/review.yml:72`: `push: branches: ['**']` runs the workflow on Dependabot's branches (its bumps are in the history: `ce31127`, `587be41`, `f19e997`), and runs started by Dependabot get a read-only `GITHUB_TOKEN` whatever `permissions: issues: write` says, so `gh issue create`/`edit` is refused. Example: Dependabot pushes `dependabot/github_actions/actions/checkout-7.x`; clippy and audit pass, then 'Update this branch's fix-list issue' gets HTTP 403 and the run and the PR's check show red for a fine change.

**Fix:** skip the fix-list step when `github.actor == 'dependabot[bot]'`, or add `branches-ignore: ['dependabot/**']` for push.

### - [x] 637. The release job's checkout leaves its write token on disk (#429 again) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-12 13:46 UTC, commit `715c493` (medium review of part 8)
- **Fixed:** 2026-12-12 23:30 UTC, on top of commit `ea2e252`. The release job's checkout has persist-credentials: false. Needs a CI run to verify.
- **Fixed:** 2026-12-13 00:30 UTC, on top of commit `ea2e252`. The release job's checkout has persist-credentials: false. Needs a CI run to verify.
- **Fixed:** 2026-12-13 01:30 UTC, on top of commit `ea2e252`. The release job's checkout has persist-credentials: false. Needs a CI run to verify.

`.github/workflows/build.yml:179`: this checkout omits `persist-credentials: false`, so the `contents: write` token is saved in `.git/config`, while every other checkout in both workflows turns it off (#429). Nothing reads it today, but any later step (a tool or script) could read the token and push tags or commits.

**Fix:** add `persist-credentials: false` to this checkout; `gh` already gets `GH_TOKEN` from env.
