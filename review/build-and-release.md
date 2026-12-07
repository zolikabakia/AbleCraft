# Code review findings: Build and release

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES.md`](../ISSUES.md).

### - [x] 12. Recording is silent in the macOS builds (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 11:50 UTC, commit `3f195e3`
- **Re-checked:** 2026-12-03 14:03 UTC, the entitlement is in the code (part 8); waiting for a try-out on a Mac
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
- **Re-checked:** 2026-12-03 14:03 UTC, the new release logic is in the code (part 8); waiting for a push to `main`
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
- **Re-checked:** 2026-12-03 14:03 UTC, the file is gone from the code (part 8); waiting for a CI run to verify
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
- **Re-checked:** 2026-12-03 14:03 UTC, still present (part 8); see also #103 for macOS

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

### - [ ] 97. Running Build by hand on any branch publishes that branch as the Latest release (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9` (part 8: `tools/`, `build-linux.sh`, `.github/`)

`.github/workflows/build.yml:6`: `workflow_dispatch` can start on any branch, and the `release` job
does not check which one. Dispatching Build on `feature/x` to try a build makes
`v<version>-<commit>` from that unreviewed branch the Latest download.

**Fix:** `if: github.ref == 'refs/heads/main'` on the `release` job.

### - [ ] 98. A commit whose tests fail is still published as the Latest release (High)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/build.yml:101`: the `release` job waits only for the three package builds. The
tests run in the separate Review workflow, which Build does not wait for, so a push to `main` that
breaks a test still becomes the Latest release.

**Fix:** add a `tests` job (`cargo test --release --offline --locked`) to `build.yml` and put it in
the `release` job's `needs`.

### - [ ] 100. The Linux release is packed by an unpinned, unchecked download (Medium)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/package-appimage.sh:39` downloads appimagetool from the moving `continuous` tag on every CI
build, with no version or checksum. If it changes, breaks or is tampered with upstream, the next
AppImage ships packed by it, or the Linux build fails for reasons outside the repository.

**Fix:** download a tagged release and check its sha256 before running it, or cache a known-good
copy.

### - [ ] 103. The macOS builds are not notarized, so macOS blocks them (High)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`tools/package-macos.sh:80`: CI signs ad hoc (`SIGN_IDENTITY: "-"`), and even with a Developer ID
the app is never sent to Apple's notary service or stapled. On macOS 15 a downloaded build shows
"Apple could not verify AbleCraft", and the right-click > Open way round, which the script's header
recommends, no longer works. The macOS counterpart of #16.

**Fix:** with a Developer ID (Apple Developer Program), notarize the `.dmg`
(`xcrun notarytool submit --wait`, then `xcrun stapler staple`). Until then, tell users in the
header and the release notes to use System Settings > Privacy & Security > Open Anyway.

### - [ ] 105. One Build run can cancel another branch's, and Build has no token limits (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/build.yml:8`: one concurrency group, `build`, with cancel-in-progress, so a run on
any branch cancels `main`'s, release included. `build.yml` has no top-level `permissions:`, so its
build jobs get the repository's default token, which `actions/checkout` leaves in `.git/config`
where `build.rs` and tests can read it; in `review.yml` the `tests` job gets `issues: write` it
does not need.

**Fix:** `group: build-${{ github.ref }}`; top-level `permissions: contents: read` in `build.yml`;
`issues: write` only on the jobs that write issues.

### - [ ] 107. The release job and the packaging scripts read the version differently (Low)

- **Status:** Open
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`

`.github/workflows/build.yml:119` accepts `version="x"` and a comment after it; the `package-*.sh`
scripts and `build.yml:33` need exactly `version = "x"`, and keep any text after the closing quote.
With `version = "0.4.0" # beta`, the files are named `0.4.0 # beta` and the tag `0.4.0`.

**Fix:** one strict pattern everywhere (`[^"]*`), and stop with an error when the version is empty.

### - [x] 305. The macOS build is likely to refuse third-party plug-ins (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `com.apple.security.cs.disable-library-validation` added to the entitlements. Not yet tried with a vendor-signed plug-in on a Mac.

`tools/package-macos.sh:80`: `codesign --options runtime` turns on the hardened runtime, whose library validation admits only Apple's or the app's own team's libraries, and CI signs ad hoc (`SIGN_IDENTITY: "-"`, `build.yml:29`) with only `audio-input` entitled. A vendor-signed CLAP or VST3 then fails with "different Team IDs".

**Fix:** add `com.apple.security.cs.disable-library-validation` to the entitlements, and check that a plug-in loads in the CI .dmg.

### - [ ] 306. The Linux AppImage needs glibc 2.38 or newer (Medium)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`.github/workflows/build.yml:47` builds on `ubuntu-24.04` and the AppImage does not bundle glibc, so on Ubuntu 22.04 or Debian 12 it fails at once with "GLIBC_2.38 not found".

**Fix:** build the Linux release on an older base (ubuntu-22.04 or a manylinux/Debian 11 container), or state the minimum glibc in BUILDING.md and the release notes.

### - [ ] 312. The AppImage script assumes x86_64 (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/package-appimage.sh:45` downloads `appimagetool-x86_64` and sets `ARCH=x86_64` whatever the machine, so on aarch64 it fails with "Exec format error" or mislabels the file.

**Fix:** take the architecture from `uname -m`, or stop with a clear message on anything but x86_64.

### - [ ] 314. The advice for opening the unsigned macOS app no longer works (Low)

- **Status:** Open
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)

`tools/package-macos.sh:9` says right-click > Open, which macOS 15 Sequoia no longer accepts; the person must use System Settings > Privacy & Security > Open Anyway.

**Fix:** update the comment, and any copy in BUILDING.md or the release notes, to the Sequoia steps.

### - [ ] 342. Installing a newer version gives no update prompt, and the install location is not remembered (Medium)

- **Status:** Open
- **Found:** 2026-12-04 12:58 UTC, commit `56a9cb3` (asked for by the person: a feature request, not a code reading)

`tools/package-windows.sh`, `tools/package-macos.sh`, `assets/linux/install.sh`: there is no installer and no update path. The Windows release is one standalone `.exe` that runs wherever it is saved; the macOS release is an `.app` dragged into place; on Linux, `install.sh` always copies to `~/.local/bin`, and the AppImage runs from wherever it is. Nothing records where AbleCraft was installed or which version is there, and AbleCraft never checks for a newer release. Example: someone has 0.3.0 in `D:\Music\AbleCraft` and downloads 0.4.0: they get a second copy in Downloads, the old one stays where shortcuts point, and nothing tells them which is which.

**Fix:**
- **An installer that knows about updates.** On each platform (Windows installer, macOS app/pkg, Linux `install.sh` and AppImage), the installer looks for an installed AbleCraft first. If there is an older version, it asks "Update AbleCraft 0.3.0 to 0.4.0?" and replaces it in place. If the same or a newer version is there, it says so and asks before reinstalling or downgrading.
- **Choose the install location and remember it.** The first install asks where to install, with each platform's usual folder as the default. The choice is saved: on Windows under `HKCU\Software\AbleCraft` (`InstallDir`, `Version`), on macOS and Linux in a small file in AbleCraft's settings folder. Later updates use the saved place without asking again, with an option to change it.
- **A safe update.** Ask to close a running AbleCraft first (the single-instance lock, `src/single.rs`, can tell). Keep settings, the User Library, plug-in lists and MCP tokens. Update shortcuts, the Start menu or app-menu entry, the icon and file associations. Offer an uninstall that removes what was installed and, only if asked, the settings.
- **Update prompts in AbleCraft itself.** At start, at most once a day and with a setting to turn it off, AbleCraft checks the latest GitHub release. If it is newer, a prompt says so with "Update now", "Later" and "Skip this version"; "Update now" downloads the installer for this platform, checks it against the release's checksum and runs it with the saved location. The check sends nothing about the person but the version.
- Tie in with #16 and #103 (signing and notarization), so the installer and the downloaded update are not blocked by SmartScreen or Gatekeeper.

### - [ ] 427. The Windows release may not start on a PC without the Visual C++ runtime (Medium)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`tools/package-windows.sh:8`: the script calls the exe one file with "nothing else needed", but it is built for the default MSVC target, which links the C runtime dynamically, and neither `.cargo/config.toml`, `Cargo.toml` nor `build.rs` sets `+crt-static`. On a fresh Windows 11 install or in Windows Sandbox without the Visual C++ Redistributable, double-clicking it shows a missing VCRUNTIME140.dll error.

**Fix:** add `[target.x86_64-pc-windows-msvc] rustflags = ["-C", "target-feature=+crt-static"]` to `.cargo/config.toml`, then try the exe in a clean Windows Sandbox.

### - [ ] 428. On macOS, double-clicking a .ablecraft or .als file does not open it (Medium)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`tools/package-macos.sh:52`: the Info.plist registers both types in CFBundleDocumentTypes, but Finder hands files over through the Apple Event open-documents call, not argv, and AbleCraft only reads `std::env::args()` (`src/main.rs:116`); nothing in `src/` or the winit/eframe forks handles that event. AbleCraft opens without the file, and if it is already running nothing happens.

**Fix:** handle `application:openURLs:` (a winit-fork hook or an objc2 NSApplicationDelegate method) and pass the paths into the open/single-instance path, or drop CFBundleDocumentTypes until then.

### - [ ] 432. The macOS release fails at random when hdiutil reports "Resource busy" (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`tools/package-macos.sh:93`: `hdiutil create` sometimes fails this way on GitHub's macOS runners; under `set -e` the macOS job fails with no retry, and `release`, which needs all three jobs, is skipped for that commit.

**Fix:** retry `hdiutil create` a few times with a short sleep, and fail only if every try fails.

### - [ ] 433. On Linux, .ablecraft files are not associated with AbleCraft (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`tools/package-appimage.sh:19`: the packed `assets/linux/ablecraft.desktop` has `Exec=ablecraft %f` but no `MimeType=` line, and no shared-mime-info XML is shipped for .ablecraft, so double-clicking a Set in Nautilus says no app is installed for it (or opens a text editor).

**Fix:** add a MimeType (for example `application/x-ablecraft`) to the desktop entry, and ship a mime package XML under usr/share/mime/packages in the AppDir and in install.sh.

### - [ ] 435. A pre-release version gives the macOS app an invalid bundle version (Low)

- **Status:** Open
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)

`tools/package-macos.sh:44`: CFBundleVersion and CFBundleShortVersionString are copied straight from Cargo.toml, but Apple allows at most three dot-separated numbers, so `0.4.0-beta.1` is handled wrongly by LaunchServices and rejected by notarization (#103).

**Fix:** strip everything after the first `-` or `+` for both keys.

### - [x] 451. Windows GNU builds get no icon, with no warning (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-06 13:32 UTC, on top of commit `d1496dd`. `build.rs` warns when a Windows build can't get its icon (a non-msvc target, or a missing `ablecraft.res`), and watches the `.res` only when it is there.

`build.rs:16`: the `.res` is linked only for `msvc` targets, so `--target x86_64-pc-windows-gnu` builds an exe without an icon silently; and `rerun-if-changed` on a missing `.res` re-runs the build script on every build.

**Fix:** print a `cargo:warning=` for windows-gnu or a missing file (see #96), and print `rerun-if-changed` only when the file exists.
