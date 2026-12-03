# AbleCraft code review

Review of AbleCraft's own code (`src/`, `build.rs`, `build-linux.sh`, `tools/`, `.github/`).
The vendored libraries (`vendor/`, CraftLibs and the crates) are not reviewed.

Two lists are kept:

- **This file:** findings from reading the code, with a fix for each, grouped by category.
- **The issues "Automated review: fix list (&lt;branch&gt;)":** one per branch, rewritten on every push
  to that branch by the Review workflow (`.github/workflows/review.yml`): clippy lints in the
  project's own code, known security holes in its dependencies (cargo audit) and the test run.
  The same report is on each run's summary page. A deleted branch's issue is closed.

Overall the code is careful: the MCP server bounds every read and checks Host, Origin and a token,
MCP file access is confined to its folder, Network Sync packets are length-checked and their
numbers validated, and the screen reads meters without taking the audio lock. The findings below
are about failure paths, limits and the build pipeline.

## How findings are tracked

Every finding keeps its number for good (new ones get the next number) and has these dates,
all in UTC:

- **Found:** when the finding was made, and at which commit.
- **Fixed:** when the fix went in. Tick the box (`- [x]`) at the same time.
- **Verified:** when the fix was checked and works (a passing CI run, a test, or a try-out on the
  platform it is about). Until then the status is "Fixed, not yet verified".
- **Re-checked:** for open findings, the last time a review saw the problem still in the code.

Status is one of **Open**, **Fixed, not yet verified** and **Verified**.

## Summary

| # | Category | Priority | Finding | Status | Found | Fixed | Verified |
|---|---|---|---|---|---|---|---|
| 1 | Audio engine | High | A panic in a worker thread freezes the audio thread for good | Open | 2026-12-03 02:32 | | |
| 5 | Audio engine | Low | The worker pool allocates on the audio thread every block | Open | 2026-12-03 02:32 | | |
| 2 | Security and network | Medium | Network Sync takes gossiped addresses without limit or check | Open | 2026-12-03 02:32 | | |
| 6 | Security and network | Low | Access tokens come from a hasher, not the system's random source | Open | 2026-12-03 02:32 | | |
| 7 | Security and network | Low | A symbolic link in the MCP folder leads outside it | Open | 2026-12-03 02:32 | | |
| 8 | Security and network | Info | Anyone on the network can change tempo and start/stop | Open | 2026-12-03 02:32 | | |
| 3 | Files | Medium | A compressed Set or preset can unpack to any size (gzip bomb) | Open | 2026-12-03 02:32 | | |
| 12 | Build and release | High | Recording is silent in the macOS builds | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 13 | Build and release | Medium | A release mixes builds from different commits | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 11 | Build and release | Medium | A second macOS workflow builds every push twice | Fixed, not yet verified | 2026-12-03 11:50 | 2026-12-03 11:55 | |
| 16 | Build and release | Medium | The Windows program is not signed, so SmartScreen warns about it | Open | 2026-12-03 12:13 | | |
| 4 | CI | Medium | CI never ran the tests | Verified | 2026-12-03 02:32 | 2026-12-03 02:32 | 2026-12-03 02:51 |
| 14 | CI | Low | The review report points to a full list that does not exist | Open | 2026-12-03 11:50 | | |
| 15 | CI | Low | A failure before the build shows "No such file" instead of the real error | Open | 2026-12-03 11:50 | | |
| 9 | Code quality | Low | About 290 clippy findings, all style | Open | 2026-12-03 02:32 | | |
| 10 | Dependencies | Low | `url` 2.5.8 has a known hole; one crate is yanked | Open | 2026-12-03 02:51 | | |

## Audio engine

### - [ ] 1. A panic in a worker thread freezes the audio thread (High)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 11:50 UTC, still present

`src/engine.rs:298` (`Pool::new`) and `Pool::run`: each worker runs `job.run()` and then
sends "done". If a track's device code panics on a worker (an index out of range in a DSP routine,
say), that worker thread ends without sending "done". With two or more workers the other workers
still hold the "done" sender, so `spin_recv(&self.done, ...)` at `:332` falls through to a blocking
`recv()` that never returns. The audio thread stops for good while holding the engine lock: no
sound, and every part of the interface that takes the lock hangs too. Later jobs sent to the dead
worker fail and run on the audio thread, so only the first hang matters, but it is permanent.

**Fix:** in the worker loop, wrap the job:
`let ok = std::panic::catch_unwind(AssertUnwindSafe(|| unsafe { job.run() })).is_ok();` and
always send "done" (with `ok`). On a failure, mark that track as faulted (silence it and report
"<device> stopped working" through `problems`) instead of running it again. Do the same around the
jobs the audio thread runs itself. Add a test with a device that panics and assert `run` returns.

### - [ ] 5. The worker pool allocates on the audio thread (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 11:50 UTC, still present

`src/engine.rs:317`: `let mut mine = vec![];` is filled every block. An allocation on the audio
thread can wait on the memory allocator's lock.

**Fix:** keep a `Vec<DevJob>` in the pool (or in `Rt`) and `clear()` it each block, or run the
local jobs straight from the `jobs` slice by index (`k % (w + 1) == 0`) plus a small fixed array
for the ones a full queue sent back.

## Security and network

### - [ ] 2. Network Sync takes gossiped addresses without limit or check (Medium)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 11:50 UTC, still present

`src/netsync.rs:345`: every address in a received packet's peer list goes into `known`, and
`targets()` (`:433`) sends each message to every known address, five times a second, for 4.5 s
after it was last heard of. A packet may list up to 255 addresses (`n` is a byte, while `MAX_GOSSIP`
only limits what AbleCraft sends), and nothing limits how many packets or ids arrive. So any device
on the network can make AbleCraft send a steady stream of UDP to any addresses it names, including
on the internet, and grow `known` and `peers` without bound (`targets` is also quadratic in their
size). Network Sync is off by default (`src/prefs.rs:260`), so this matters once it is turned on.

**Fix:** in `Packet::decode`, refuse `n > MAX_GOSSIP`. Only keep gossiped addresses that are
private, link-local or loopback (`Ipv4Addr::is_private`, `is_link_local`, `is_loopback`), or in the
sender's own subnet. Cap `known` and `peers` (for example 32 each, dropping the oldest), and use a
`HashSet` in `targets`.

### - [ ] 6. Access tokens do not come from the system's random source (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 11:50 UTC, still present

`src/mcp_live.rs:478` (`new_token`, also used for session ids) builds tokens from `RandomState`
hashes of the time and the process id. `RandomState`'s keys are random, so this is hard to guess in
practice, but it is not a cryptographic generator.

**Fix:** `getrandom::fill(&mut [0u8; 32])` and hex-encode it.

### - [ ] 7. A symbolic link in the MCP folder leads outside it (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 11:50 UTC, still present

`src/mcp.rs:90` (`inside`) refuses `..`, absolute paths and drive letters, but a link inside the MCP
folder (`mixes -> /home/me`) still lets `open_set`, `save_set` and `export_audio` reach other
folders. Only someone who can already write to that folder can make such a link.

**Fix:** after joining, `canonicalize` the parent folder and check it `starts_with` the
canonicalized MCP folder; for a new file, check its parent, and refuse when the file itself is a
link (`symlink_metadata`).

### - [ ] 8. Anyone on the network can change tempo and start/stop (Info)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`

By design (as with Ableton Link) Network Sync has no pairing or password: with it on, any device on
the same network can set the tempo and, when Start/Stop Sync is on, start and stop the transport.

**Fix:** say so next to the Network Sync setting. If it matters later, add an optional shared
session name or key that packets must carry (an HMAC over the packet with the key).

## Files

### - [ ] 3. A compressed Set or preset can unpack to any size (Medium)

- **Status:** Open
- **Found:** 2026-12-03 02:32 UTC, commit `735e2e3`
- **Re-checked:** 2026-12-03 11:50 UTC, still present

`src/library.rs:115` (`read_maybe_gz`, used for `.als` Sets and `.adg`/`.adv` presets): the gzip
stream is unpacked with `read_to_string` and no limit. A small file (a few MB) built to unpack to
tens of GB makes AbleCraft use up the memory and be killed, which breaks the never-crash rule for
files downloaded from anywhere.

**Fix:** `GzDecoder::new(&raw[..]).take(LIMIT + 1).read_to_string(...)` with a limit such as
512 MB, and return "too big to open" when more than `LIMIT` bytes come out.

## Build and release

### - [x] 12. Recording is silent in the macOS builds (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Fixed:** 2026-12-03 11:55 UTC
- **Verified:** waiting for a CI macOS build, then recording on a Mac

`tools/package-macos.sh` signed the app with the hardened runtime (`--options runtime`) but without
an entitlements file. Under the hardened runtime macOS blocks microphone input unless the app has
`com.apple.security.device.audio-input`. The CI builds sign this way (`SIGN_IDENTITY: "-"`), so an
armed track recorded silence and macOS never showed the permission prompt that
`NSMicrophoneUsageDescription` is there for.

**Fix:** the script now writes an entitlements file with `com.apple.security.device.audio-input`
and passes it to `codesign --entitlements`. **To verify:** install the `.dmg` from the next CI run,
arm a track and record: macOS should ask for the microphone, and the clip should have sound.
`codesign -d --entitlements - /Applications/AbleCraft.app` should list the entitlement.

### - [x] 13. A release mixes builds from different commits (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Fixed:** 2026-12-03 11:55 UTC
- **Verified:** waiting for the next push to `main`

`.github/workflows/build.yml` (`release` job) made the release and tag `v<version>` once, at the
first commit with that version, and every later push uploaded over its files with `--clobber`. The
job also ran when a platform failed (`if: !cancelled()`), so only the platforms that built were
replaced. After five pushes at 0.3.0 with a failed macOS build on the fifth, `v0.3.0` held Windows
and Linux files from push 5, macOS files from push 4, and a tag pointing at push 1's source.

**Fix:** the release job now runs only when every build succeeded, and each commit gets its own
release and tag, `v<version>-<commit>` (for example `v0.3.0-3f195e3`), marked Latest. Building the
same commit again by hand replaces that release's files. Nothing is deleted: older releases stay,
and can be removed by hand on the Releases page. **To verify:** after the next push to `main`, the
Releases page shows `v<version>-<commit>` as Latest, with all four files and the tag on that commit.

### - [x] 11. A second macOS workflow builds every push twice (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3` (untracked file in the working tree)
- **Fixed:** 2026-12-03 11:55 UTC
- **Verified:** waiting for the next push to `main`

`.github/workflows/build-macos.yml` was an old copy of the `macos` job in `build.yml` (same matrix,
script and artifact names), left over from before commit `c67a9cc` merged the builds into one
workflow. Once committed, every push would run four Mac builds instead of two, without a
concurrency group to cancel older runs and with the default token permissions, and its `.dmg`
files would never reach the Releases page.

**Fix:** the file is deleted. **To verify:** the next push to `main` starts one Build run with two
macOS jobs.

### - [ ] 16. The Windows program is not signed, so SmartScreen warns about it (Medium)

- **Status:** Open
- **Found:** 2026-12-03 12:13 UTC, commit `3f195e3`

`tools/package-windows.sh` copies `ablecraft.exe` to `dist/` unsigned, and the `windows` job in
`.github/workflows/build.yml` uploads it as it is. Windows SmartScreen shows "Windows protected
your PC" (unknown publisher) for every download, and some antivirus programs flag it.

**Fix:** sign the `.exe` in the `windows` job, after `package-windows.sh` and before the upload,
with a timestamp, and keep the certificate's login in the repository's secrets. Use the same
certificate for every release: SmartScreen builds trust per certificate as people install it, so
the warning fades over the first weeks or months, not on the first signed release (an EV
certificate no longer skips this). Options, as of December 2026 (check prices and rules first):

- **SignPath Foundation:** free for open-source projects. Everything shipped, `vendor/` included,
  must be open source, builds must come from the repository, and everyone on the team needs
  two-factor sign-in. The publisher shows as "SignPath Foundation". It has a GitHub Action.
- **Certum Open Source Code Signing** (the cloud version, SimplySign): about €69 for the first year,
  publisher "Open Source Developer, &lt;name&gt;". Signed with `signtool`.
- **Azure Artifact Signing** (Trusted Signing): $9.99 a month, with an official GitHub Action, but
  individual developers must be in the US or Canada; elsewhere only registered organizations.

Apply to SignPath first; Certum if it is not accepted. **To verify:** the downloaded `.exe` shows
the publisher under Properties → Digital Signatures, and `signtool verify /pa` passes on it.

## CI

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

`.github/review-report.py:116`: when the issue body limit is reached, the report says "... and N
more (full list in the run's `review-report` artifact)". But the artifact is the same cut-off
`review-report.md`: the extra items are dropped before anything is printed.

**Fix:** write the full list to a second file and upload that as the artifact as well, or change
the message to say the list was cut.

### - [ ] 15. A failure before the build shows "No such file" instead of the real error (Low)

- **Status:** Open
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`

`.github/workflows/build.yml`, the "Show the build errors" steps (macOS, Linux and Windows): they
run on any `failure()`, but `build.log` only exists once the build step has started. If checkout,
the Rust install or the cache step fails, the annotation reads
`grep: build.log: No such file or directory` and hides the real error.

**Fix:** give the build steps an `id: build` and run the error step only with
`if: failure() && steps.build.outcome == 'failure'`, or start it with `[ -f build.log ] || exit 0`.

## Code quality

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

## Dependencies

### - [ ] 10. Dependencies: one advisory to fix, some to watch (Low)

- **Status:** Open
- **Found:** 2026-12-03 02:51 UTC, commit `044252c`

From cargo audit (the issue "Automated review: fix list (main)" keeps this current):

- **`url` 2.5.8, RUSTSEC-2026-0592:** a stack overflow in `Url::origin()` on nested `blob:` URLs.
  It comes in through `eframe` -> `egui-winit` -> `webbrowser` (opening links), so AbleCraft
  only meets it with URLs it opens itself. **Fix:** `cargo update -p url --precise 2.5.9`, then
  re-vendor (`cargo vendor` into `vendor/crates`, as the vendoring notes describe) and build with
  `--offline --locked`.
- **`pin-project-lite` 0.2.17 is yanked:** `cargo update -p pin-project-lite` with the same re-vendor.
- **Unmaintained** (`chrono`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive`): all come
  in through other libraries. Nothing to do now; replace them if their parent crates do.
