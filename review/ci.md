# Code review findings: CI

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(136).md`](../ISSUES(136).md).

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
- **Validation 2026-12-30 (separate reviewer), unproven:** Right by reading, and the text test fails with the group per branch again. How GitHub queues the jobs was not run: needs the 1185 try-out in docs/TRY-OUTS.md. The named test itself fails on a Windows checkout with CRLF line endings (see the new finding).
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:43 UTC. One release group for each commit, so only a second release of the same commit can take a waiting one's place.
- **To verify:** `packaging_tests::a_rebuilt_release_gets_its_latest_mark`; docs/TRY-OUTS.md

`.github/workflows/build.yml:199`: All release jobs share the group `release-<ref>`, and GitHub keeps only one waiting job per group, so a later arrival cancels the one already waiting even with `cancel-in-progress: false`. Example: Release A is uploading and the newest commit B's release job is waiting. A re-run of older commit C reaches its release job, so GitHub cancels B's waiting job. B never gets a release, and an older build stays Latest until the next push.

**Fix:** Give each run its own release group, since Latest is already decided by comparing with the branch head, or use a queue setting that keeps every waiting job if GitHub offers one.

### - [x] 1306. The Rust cache holds nothing, so every CI job compiles all dependencies from scratch (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), partial:** The setting is in all six cache steps, but GitHub's caches after build 52856151831 (commit 265f01ee) are only 21 to 25 MB (tests on ubuntu-22.04, ubuntu-24.04 and macos-15), up from about 0 MB: a full set of built crates would be hundreds of MB. The action keeps only the crates `cargo metadata --no-deps` lists, and that is just `ablecraft`, not the path crates in `vendor/`. To fix: keep the vendored crates' build output too, for example with `actions/cache` on `target/` keyed on Cargo.lock and the vendor folder, leaving out AbleCraft's own output and the incremental folder; mind GitHub's 10 GB limit per repository across the jobs. Check that the script or test reads what is really kept, then that the second build compiles far less.
- **Validation 2026-12-31 (separate reviewer), unproven:** Right by reading, and both tests fail with their parts taken out (10 tried). The linux job's build was tried for real twice in a fresh checkout at the same path under WSL: 440 crates compiled the first time, only AbleCraft the second. Still to see on GitHub: a second Build run on main after a green first one, whose first vendor-cache step says the cache was restored and whose build compiles only ablecraft, with ten vendor- caches under 10 GB together.
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:14 UTC. Every rust-cache step (four jobs in build.yml, two in review.yml) keeps the crates in vendor/ too (`cache-workspace-crates: true`), and the tests' two Ubuntus have a cache each. The saved size shows only on GitHub: a row in docs/TRY-OUTS.md 2026-12-30 23:43 UTC: After the validation: Swatinem/rust-cache is replaced. A shared action of the project's own (`.github/actions/vendor-cache`, with GitHub's actions/cache pinned to a commit) keeps `target/` without anything of AbleCraft's, and `tools/ci-cache.sh` does the work. Cargo also has to find the vendored files as old as they were, or it builds the crates in vendor/craft-libs and vendor/soundcraft-* again: every job gives them one fixed date. A stale cache can't pass for a right one: its name holds Git's sums of vendor/, .cargo/, Cargo.toml, Cargo.lock and the script, the Rust version and the system image, only that very name is taken, and AbleCraft and its tests are compiled in every run. Only main keeps caches, ten in all; the review's tests read those of Build's. Tried for real on Linux with the linux job's build in two fresh checkouts: 440 crates compiled the first time, 1 (AbleCraft) the second; about 520 MB packed for a job, so 5 to 6 GB of GitHub's 10 for all
- **To verify:** `packaging_tests::a_kept_build_spares_vendor_and_never_ablecraft` (the script with Cargo on a small project in a new checkout), `packaging_tests::every_building_job_keeps_what_it_built_of_vendor`. On GitHub, in the second Build run after the push that has a green first one: each job's first `vendor-cache` step says the cache was restored, its build's log has `Compiling ablecraft` and no other crate, and Actions > Caches lists ten `vendor-...` caches of some hundred MB, under 10 GB together. A job that failed keeps nothing, so it has its cache one green run later (docs/TRY-OUTS.md)

`.github/workflows/build.yml:78`: Swatinem/rust-cache drops crates that lie inside the workspace, and all of AbleCraft's are in vendor/crates; `gh cache list` shows caches of about 1 KB. The same step is at lines 37, 120 and 171, and in review.yml at 44 and 120. Example: In the successful Build run 52775246778, the linux job reports 'Cache Size: ~0 MB (1680 B)' and 'full match: true', then compiles for 15 min 27 s. Every push repeats this in every job, and a newer push often cancels the run before it can release. If the cache is filled without a key per runner, build scripts built on 24.04 could be restored on 22.04, whose glibc is older.

**Fix:** Set `cache-workspace-crates: true` (the pinned version lists it as an input), check the saved size, and give the tests matrix a `key: ${{ matrix.runner }}`, because ubuntu-22.04 and 24.04 share one cache key today.

### - [x] 1310. A deleted branch's fix-list issue can come back open and stay open (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** The step's own shell code ran in Linux with a stand-in `gh`: a missing branch leaves the list alone, any other answer updates it, and the test fails with the check out. Only GitHub can show its real answer: delete a branch while its Review run goes and look for "The branch ... is gone" in the log and a list that stays closed.
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:14 UTC. The step asks GitHub for the branch first and leaves the list alone when it is gone (only a "not found" counts: with no answer it is updated as before)
- **To verify:** `a_deleted_branchs_fix_list_stays_closed` (main.rs, Linux and Mac: the step's own script run with a stand-in `gh`), and the row in docs/TRY-OUTS.md

`.github/workflows/review.yml:100`: The delete run has its own concurrency group, so it doesn't stop a review of that branch still running, and that review then reopens or creates the issue without checking that the branch exists. Example: Someone pushes to a branch and deletes it a minute later. close-branch-list closes the issue within seconds. The review job, still in clippy, finishes minutes later and runs `gh issue reopen` (or `gh issue create`), so a list for a branch that no longer exists stays open for good.

**Fix:** Before updating the issue, ask GitHub whether the branch still exists and skip the step when it doesn't.

### - [x] 1322. The test a_kept_build_spares_vendor_and_never_ablecraft fails on every GitHub test job (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:14 UTC, commit `fd7e4dc7` (Cycle 15 second validation and GitHub build 52865857142)
- **Fixed:** 2026-12-31 00:14 UTC. The test runs Cargo with `CARGO_TERM_COLOR=never`.
- **To verify:** `packaging_tests::a_kept_build_spares_vendor_and_never_ablecraft` in GitHub's own test jobs; here it failed with `CARGO_TERM_COLOR=always` before the change and passes after it

`src/main.rs:896`: GitHub's jobs set CARGO_TERM_COLOR=always, so Cargo's colour codes stand between "Compiling" and the crate's name, which the test looks for in one piece. Example: Build run 52865857142 (commit fd7e4dc7) failed in the tests of ubuntu-22.04 and ubuntu-24.04, so no release was made.

**Fix:** Run Cargo in the test with CARGO_TERM_COLOR=never.

### - [x] 1399. A kept build can be reused on a runner image with a different compiler or SDK, although the header says the system image is in the cache's name (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-31 00:56 UTC, commit `f6caacae` (Cycle 16 medium review)
- **Fixed:** 2026-12-31 02:43 UTC. The runner image's version is part of the cache's key beside its name
- **To verify:** `a_kept_build_spares_vendor_and_never_ablecraft`; on GitHub: `docs/TRY-OUTS.md`

`tools/ci-cache.sh:18`: Only `$ImageOS` goes into the key, which names the system family (such as win25 or macos15) and not the image's version, while Luau and other C/C++ code in vendor/ is built with the image's own compiler. Example: GitHub updates the Visual Studio tools or Xcode in windows-latest or macos-15 without changing ImageOS. The job restores C++ objects built by the other compiler version. If they came from a newer one, as can happen while images roll out, linking can fail with unresolved C++ library symbols, or a recorded Xcode library path no longer exists. The cache counts as a hit, so it is never saved again, and every run fails until vendor/, Rust or the script changes.

**Fix:** Add `$ImageVersion` to the key, or the C/C++ compiler's version if a new cache per image is too many; check that the caches still fit GitHub's 10 GB.
