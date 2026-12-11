# Code review findings: Build and release

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(89).md`](../ISSUES(89).md).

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

### - [x] 97. Running Build by hand on any branch publishes that branch as the Latest release (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9` (part 8: `tools/`, `build-linux.sh`, `.github/`)
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The release job runs only on main (if: github.ref == refs/heads/main); Build run by hand elsewhere builds but releases nothing.

`.github/workflows/build.yml:6`: `workflow_dispatch` can start on any branch, and the `release` job
does not check which one. Dispatching Build on `feature/x` to try a build makes
`v<version>-<commit>` from that unreviewed branch the Latest download.

**Fix:** `if: github.ref == 'refs/heads/main'` on the `release` job.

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

### - [x] 105. One Build run can cancel another branch's, and Build has no token limits (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. No workflow-wide group: each build job cancels only its own earlier run on the same branch (a group per ref and job); build.yml reads only by default (top-level permissions: contents: read), the release job alone writes; review.yml gives issues: write only to the jobs that write the fix list.
- **Note:** 2026-12-11 13:45 UTC. CI run 48788323755 (2026-12-11) shows every Build job with Contents: read. The concurrency half (one branch's run can't cancel another's) needs two Build runs on different branches at once; Build runs on pushes to main only, so it needs a manual run.

`.github/workflows/build.yml:8`: one concurrency group, `build`, with cancel-in-progress, so a run on
any branch cancels `main`'s, release included. `build.yml` has no top-level `permissions:`, so its
build jobs get the repository's default token, which `actions/checkout` leaves in `.git/config`
where `build.rs` and tests can read it; in `review.yml` the `tests` job gets `issues: write` it
does not need.

**Fix:** `group: build-${{ github.ref }}`; top-level `permissions: contents: read` in `build.yml`;
`issues: write` only on the jobs that write issues.

### - [x] 107. The release job and the packaging scripts read the version differently (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-03 14:03 UTC, commit `cf199d9`
- **Note:** 2026-12-08 18:13 UTC. 2026-12-08: the three packaging scripts now read the version with one strict pattern (the text between the quotes only) and stop when it is empty. Still open: build.yml reads it its own way (the .github folder, not changed here).
- **Fixed:** 2026-12-08 18:18 UTC, on top of commit `d57bb02`. The rest of it: build.yml's macOS step now reads the version with the same strict pattern as the release job and the packaging scripts.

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

### - [x] 342. Installing a newer version gives no update prompt, and the install location is not remembered (Medium)

- **Status:** Fixed in part, see #559
- **Found:** 2026-12-04 12:58 UTC, commit `56a9cb3` (asked for by the person: a feature request, not a code reading)
- **Note:** 2026-12-08 20:03 UTC. 2026-12-08: fixed in part - a Windows installer (tools/ablecraft-setup.iss, made by package-windows.sh when Inno Setup is there, and in the releases): it finds an earlier install and asks before updating it in place (or reinstalling or downgrading), remembers where it went in HKCU Software AbleCraft (InstallDir, Version), closes a running AbleCraft, adds the Start menu entry and the .ablecraft type, and its uninstaller keeps the settings unless asked. Still open: AbleCraft checking for updates itself, and macOS and Linux installers.
- **Fixed:** 2026-12-09 06:10 UTC, on top of commit `d57bb02`. The rest of it, as the person chose (no update check inside AbleCraft - one download per platform that updates the earlier install): the Windows setup always shows the install-folder page, offering the last folder; Linux gets a .tar.gz with install.sh, which remembers its folder and version (install.conf in AbleCraft's settings folder), asks before updating, reinstalling or going back, takes --dir and --remove; the macOS .dmg updates by dragging onto Applications (Replace). Release notes say how. install.sh tried here: install into a chosen folder, update in place there, remove.

`tools/package-windows.sh`, `tools/package-macos.sh`, `assets/linux/install.sh`: there is no installer and no update path. The Windows release is one standalone `.exe` that runs wherever it is saved; the macOS release is an `.app` dragged into place; on Linux, `install.sh` always copies to `~/.local/bin`, and the AppImage runs from wherever it is. Nothing records where AbleCraft was installed or which version is there, and AbleCraft never checks for a newer release. Example: someone has 0.3.0 in `D:\Music\AbleCraft` and downloads 0.4.0: they get a second copy in Downloads, the old one stays where shortcuts point, and nothing tells them which is which.

**Fix:**
- **An installer that knows about updates.** On each platform (Windows installer, macOS app/pkg, Linux `install.sh` and AppImage), the installer looks for an installed AbleCraft first. If there is an older version, it asks "Update AbleCraft 0.3.0 to 0.4.0?" and replaces it in place. If the same or a newer version is there, it says so and asks before reinstalling or downgrading.
- **Choose the install location and remember it.** The first install asks where to install, with each platform's usual folder as the default. The choice is saved: on Windows under `HKCU\Software\AbleCraft` (`InstallDir`, `Version`), on macOS and Linux in a small file in AbleCraft's settings folder. Later updates use the saved place without asking again, with an option to change it.
- **A safe update.** Ask to close a running AbleCraft first (the single-instance lock, `src/single.rs`, can tell). Keep settings, the User Library, plug-in lists and MCP tokens. Update shortcuts, the Start menu or app-menu entry, the icon and file associations. Offer an uninstall that removes what was installed and, only if asked, the settings.
- **Update prompts in AbleCraft itself.** At start, at most once a day and with a setting to turn it off, AbleCraft checks the latest GitHub release. If it is newer, a prompt says so with "Update now", "Later" and "Skip this version"; "Update now" downloads the installer for this platform, checks it against the release's checksum and runs it with the saved location. The check sends nothing about the person but the version.
- **Note:** 2026-12-09 08:07 UTC. Updating an all-users install with the default per-user choice installs a second copy, and both share one HKCU key: see #559.
- Tie in with #16 and #103 (signing and notarization), so the installer and the downloaded update are not blocked by SmartScreen or Gatekeeper.

### - [x] 428. On macOS, double-clicking a .ablecraft or .als file does not open it (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 20:03 UTC, on top of commit `d57bb02`. macOS: craft-platform's Apple-event handler is on (feature apple-events, through fmv-macos-events 0.1.0, vendored by hand from crates.io with its checksum checked) and installed before the window opens (src/main.rs), so a Set double-clicked in Finder, opened with AbleCraft or dropped on its Dock icon reaches the open path, also when AbleCraft is already running. Compiles for aarch64-apple-darwin here; a try-out on a Mac will verify it.

`tools/package-macos.sh:52`: the Info.plist registers both types in CFBundleDocumentTypes, but Finder hands files over through the Apple Event open-documents call, not argv, and AbleCraft only reads `std::env::args()` (`src/main.rs:116`); nothing in `src/` or the winit/eframe forks handles that event. AbleCraft opens without the file, and if it is already running nothing happens.

**Fix:** handle `application:openURLs:` (a winit-fork hook or an objc2 NSApplicationDelegate method) and pass the paths into the open/single-instance path, or drop CFBundleDocumentTypes until then.

### - [x] 432. The macOS release fails at random when hdiutil reports "Resource busy" (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:13 UTC, on top of commit `d57bb02`. The macOS packaging script tries hdiutil create up to five times, 5 s apart, before giving up.

`tools/package-macos.sh:93`: `hdiutil create` sometimes fails this way on GitHub's macOS runners; under `set -e` the macOS job fails with no retry, and `release`, which needs all three jobs, is skipped for that commit.

**Fix:** retry `hdiutil create` a few times with a short sleep, and fail only if every try fails.

### - [x] 433. On Linux, .ablecraft files are not associated with AbleCraft (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 19:03 UTC, on top of commit `d57bb02`. The desktop entry names the type (MimeType=application/x-ablecraft), assets/linux/ablecraft-mime.xml describes it (*.ablecraft), and both install.sh (into ~/.local/share/mime, with update-mime-database) and the AppImage (usr/share/mime/packages) carry it.

`tools/package-appimage.sh:19`: the packed `assets/linux/ablecraft.desktop` has `Exec=ablecraft %f` but no `MimeType=` line, and no shared-mime-info XML is shipped for .ablecraft, so double-clicking a Set in Nautilus says no app is installed for it (or opens a text editor).

**Fix:** add a MimeType (for example `application/x-ablecraft`) to the desktop entry, and ship a mime package XML under usr/share/mime/packages in the AppDir and in install.sh.

### - [x] 435. A pre-release version gives the macOS app an invalid bundle version (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:19 UTC, commit `db0b913` (targeted review of part 8: workflows, build and packaging scripts)
- **Fixed:** 2026-12-08 18:13 UTC, on top of commit `d57bb02`. The macOS bundle's version keys take the version without a pre-release or build part (everything from the first - or +), as Apple asks.

`tools/package-macos.sh:44`: CFBundleVersion and CFBundleShortVersionString are copied straight from Cargo.toml, but Apple allows at most three dot-separated numbers, so `0.4.0-beta.1` is handled wrongly by LaunchServices and rejected by notarization (#103).

**Fix:** strip everything after the first `-` or `+` for both keys.

### - [x] 451. Windows GNU builds get no icon, with no warning (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-05 14:21 UTC, commit `db0b913` (targeted review of the rest of part 2, `main.rs` and `build.rs`)
- **Fixed:** 2026-12-06 13:32 UTC, on top of commit `d1496dd`. `build.rs` warns when a Windows build can't get its icon (a non-msvc target, or a missing `ablecraft.res`), and watches the `.res` only when it is there.

`build.rs:16`: the `.res` is linked only for `msvc` targets, so `--target x86_64-pc-windows-gnu` builds an exe without an icon silently; and `rerun-if-changed` on a missing `.res` re-runs the build script on every build.

**Fix:** print a `cargo:warning=` for windows-gnu or a missing file (see #96), and print `rerun-if-changed` only when the file exists.

### - [x] 558. The Windows installer won't build for a pre-release version (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 13:10 UTC, on top of commit `289c039`. package-windows.sh passes the version without its pre-release or build part as NumVersion, and the setup uses it for VersionInfoVersion, so ISCC accepts versions such as 1.2.0-beta.1. Not yet run in CI.

`tools/ablecraft-setup.iss:26` sets `VersionInfoVersion={#AppVersion}`, which Inno Setup accepts only as up to four numbers, and `tools/package-windows.sh` passes the full Cargo.toml version. With version 0.4.0-beta.1, ISCC stops with 'Value of [Setup] section directive VersionInfoVersion is invalid', the Windows job fails, and the release job, which needs every platform, publishes nothing.

**Fix:** Give `VersionInfoVersion` only the numbers (strip anything after `-` or `+` in package-windows.sh and pass it as a second define), as package-macos.sh does for the bundle version (#435).

### - [x] 559. Updating a Windows install made for all users can install a second copy instead (#342's fix doesn't cover it) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 13:10 UTC, on top of commit `289c039`. The setup keeps the install mode chosen last time (UsePreviousPrivileges) and writes its registry keys under HKA, so an all-users install records its folder where an all-users update reads it; the installed version is read from HKLM, then HKCU. Not yet run in CI.

`tools/ablecraft-setup.iss:64`: the installed version and folder are kept only in HKCU (lines 64-65, read on line 79), while `UsePreviousAppDir` looks in the current mode's uninstall key and the privileges dialog defaults to per-user every time. With 0.3.0 installed for all users (Program Files), the 0.4.0 setup with its default 'for me only' asks 'Update AbleCraft 0.3.0 to 0.4.0?' but offers %LOCALAPPDATA%\Programs\AbleCraft: two installs, two Start menu and uninstall entries, and uninstalling either deletes HKCU\Software\AbleCraft, which the other still uses.

**Fix:** Store and read the install mode too, or read Inno's uninstall key under both HKLM and HKCU and pick the matching mode; don't put the shared `uninsdeletekey` on the HKCU key both installs use.

### - [x] 563. The installers call a move between a release and its pre-release an update the wrong way round (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 17:45 UTC, on top of commit `289c039`. install.sh and the Windows setup compare versions in semver order: the build part is ignored and a pre-release is older than its release. The install.sh comparison was tried on 7 pairs (0.3.0 vs 0.3.0-beta.1, +build, beta.2 vs beta.10, 0.10.0 vs 0.9.0...); the setup's needs a CI build.

`assets/linux/install.sh:75` drops everything after `-` before comparing, so 0.3.0 installed and 0.3.0-beta.1 offered is asked as 'Update AbleCraft 0.3.0 to 0.3.0-beta.1?', really a downgrade; `tools/ablecraft-setup.iss`'s `CompareVersions` (lines 90-91) does the same, and neither strips `+build`, so `StrToIntDef('0+abc')` is 0 and 1.2.3+abc compares wrongly.

**Fix:** Compare the numbers first and, when they are equal, treat the version with a pre-release part as older (semver order); strip `+...` in both places.

### - [x] 567. A macOS build made without SIGN_IDENTITY isn't signed as a bundle, so a shared copy shows as 'damaged' (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-09 08:07 UTC, commit `cdd0794` (medium review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-09 17:45 UTC, on top of commit `289c039`. package-macos.sh signs the bundle ad hoc when no SIGN_IDENTITY is given. Needs a Mac to try.

`tools/package-macos.sh:77`: without SIGN_IDENTITY only the linker's signature on the binary remains, none on the bundle as a whole. On Apple silicon, Gatekeeper usually calls such a downloaded app 'damaged' instead of offering Open Anyway as the header comment describes: a .dmg made with `sh tools/package-macos.sh` on an M-series Mac and shared gives 'AbleCraft is damaged and can't be opened' with no Open Anyway (see #314).

**Fix:** When SIGN_IDENTITY is empty, ad-hoc sign the bundle (`codesign --force --deep -s - "$APP"`), as CI already does with SIGN_IDENTITY="-".

### - [ ] 591. After building with `ablecraft.res` missing, putting it back still builds the Windows program without its icon (from #451's fix) (Low)

- **Status:** Open
- **Found:** 2026-12-11 14:37 UTC, commit `558d2f5` (by hand, trying out #96: a release build with the file moved away, then put back)

`build.rs:16`: when `assets/icon/ablecraft.res` is missing, the script watches only `build.rs` (`rerun-if-changed=build.rs`), so Cargo never runs it again when the file comes back: the next builds replay the old warning ('assets/icon/ablecraft.res is missing: this build has no icon') and link no icon, until `build.rs` itself changes or the build folder is cleaned. Tried on 2026-12-11: with the file back, two further `cargo build --release` runs still printed the warning; touching `build.rs` brought the icon back.

**Fix:** When the file is missing, watch its folder (`cargo:rerun-if-changed=assets/icon`), so the file coming back runs the script again; watching the missing file itself would run it on every build.
