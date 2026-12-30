# Code review findings: CI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(190).md`](../ISSUES(190).md).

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

### - [x] 430. A push to main can cancel main's own release halfway through its upload (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The release job has its own group, release-<ref>, with cancel-in-progress off: a newer run's release waits instead of cutting an upload short.

`.github/workflows/build.yml:8`: the single `build` concurrency group with cancel-in-progress also cancels the release job while `gh release create` or `gh release upload --clobber` runs, leaving a draft release or a tag with only some files that nothing cleans up. #105 is about other branches cancelling main; this is main against main.

**Fix:** give the release job its own concurrency group with `cancel-in-progress: false`, or cancel only the build jobs.

### - [x] 1185. The newest commit's release can be dropped when an older run is re-run or Build is started by hand (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. One release group for each commit, so only a second release of the same commit can take a waiting one's place.
- **To verify:** `packaging_tests::a_rebuilt_release_gets_its_latest_mark`; docs/TRY-OUTS.md

`.github/workflows/build.yml:199`: All release jobs share the group `release-<ref>`, and GitHub keeps only one waiting job per group, so a later arrival cancels the one already waiting even with `cancel-in-progress: false`. Example: Release A is uploading and the newest commit B's release job is waiting. A re-run of older commit C reaches its release job, so GitHub cancels B's waiting job. B never gets a release, and an older build stays Latest until the next push.

**Fix:** Give each run its own release group, since Latest is already decided by comparing with the branch head, or use a queue setting that keeps every waiting job if GitHub offers one.

### - [x] 1186. Re-running a release that was interrupted can report success while the release stays hidden (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. A release that exists is published too (`--draft=false`); the job's steps are in `tools/release.sh`, so a test can run them.
- **To verify:** `packaging_tests::a_release_is_published_and_marked_or_the_job_fails` (Linux and macOS)

`.github/workflows/build.yml:236`: `gh release create` with files first makes a draft, uploads, then publishes. If the job dies in between, the re-run's `gh release view` finds the draft, and `gh release edit "$T" "$LATEST"` never publishes it. Example: The runner is lost, or a person cancels the job, during the upload of the installers. The re-run takes the 'already has a release' branch and uploads the files with --clobber, but the release is still a draft that visitors can't see.

**Fix:** Pass `--draft=false` in that `gh release edit`.

### - [x] 1190. One failed GitHub API call leaves the newest build not marked Latest, with no message (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. The question is asked up to five times; with no answer the job fails and releases nothing.
- **To verify:** `packaging_tests::a_release_is_published_and_marked_or_the_job_fails` (Linux and macOS)

`.github/workflows/build.yml:230`: In the Publish release step, `gh api ... 2>/dev/null || true` turns any error into a HEAD_SHA that doesn't match, which is treated as 'an older commit' and gives `--latest=false`. Example: The API returns a 502 or a rate-limit error while main's newest commit is being released. The job is green, but the Releases page keeps offering the previous version as Latest.

**Fix:** Retry the call, and fail the step when no SHA comes back.
