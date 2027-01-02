# Code review findings: Build and release

Each finding in this category, in full. The rules for recording findings, the review's
progress and the Work list of every finding are in [`ISSUES(114).md`](../ISSUES(114).md).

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

### - [x] 305. The macOS build is likely to refuse third-party plug-ins (High)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 06:42 UTC, commit `53c9200` (part 8, third pass)
- **Fixed:** 2026-12-04 07:33 UTC, on top of commit `3f50821` (not yet committed). `com.apple.security.cs.disable-library-validation` added to the entitlements. Not yet tried with a vendor-signed plug-in on a Mac.

`tools/package-macos.sh:80`: `codesign --options runtime` turns on the hardened runtime, whose library validation admits only Apple's or the app's own team's libraries, and CI signs ad hoc (`SIGN_IDENTITY: "-"`, `build.yml:29`) with only `audio-input` entitled. A vendor-signed CLAP or VST3 then fails with "different Team IDs".

**Fix:** add `com.apple.security.cs.disable-library-validation` to the entitlements, and check that a plug-in loads in the CI .dmg.

### - [x] 342. Installing a newer version gives no update prompt, and the install location is not remembered (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-04 12:58 UTC, commit `56a9cb3` (asked for by the person: a feature request, not a code reading)
- **What is still missing (builder, 2026-12-20 21:55 UTC, on top of commit `71964953`):** no code. Its rest was #559 (a Windows all-users install updated as a second copy), fixed 2026-12-09 and waiting only for its check; the update check inside AbleCraft was left out by the person's choice (2026-12-09: one download per platform that updates the earlier install, no check in the app). What #342 still lacked was proof: the Linux half had no test of its own, so one is added. The Windows half needs the installer run (try-outs 342 and 559).
- **To verify:** `desktop::install_script_tests::an_update_goes_where_the_last_install_went` (Linux, in the ubuntu test jobs): installed with `--dir`, a newer install without it replaces the program in the chosen folder, makes no second copy in `~/.local/bin`, and writes down the folder and the new version. It should fail with install.sh's `bin_dir="${old_dir:-$HOME/.local/bin}"` changed to `bin_dir="$HOME/.local/bin"` (not run here: running install.sh on this Windows machine was refused by the safety check, as the script deletes an old copy). And try-outs 342 and 559 with the Windows setup.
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
- **Note:** 2026-12-17 22:58 UTC. The build side checked in release v0.3.180-81db5c7 (run 50167416336): Info.plist lists the `ablecraft` and `als` document types. Opening from Finder still needs a Mac. The handler is installed only on the first-launch path: #700.

`tools/package-macos.sh:52`: the Info.plist registers both types in CFBundleDocumentTypes, but Finder hands files over through the Apple Event open-documents call, not argv, and AbleCraft only reads `std::env::args()` (`src/main.rs:116`); nothing in `src/` or the winit/eframe forks handles that event. AbleCraft opens without the file, and if it is already running nothing happens.

**Fix:** handle `application:openURLs:` (a winit-fork hook or an objc2 NSApplicationDelegate method) and pass the paths into the open/single-instance path, or drop CFBundleDocumentTypes until then.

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
- **Note:** 2026-12-11 16:41 UTC. A try-out on 2026-12-11 of package-macos.sh with stand-in tools and no SIGN_IDENTITY: it runs `codesign --force --deep --sign -` on the bundle. Whether a shared copy then opens on Apple silicon still needs a Mac.
- **Note:** 2026-12-17 22:58 UTC. CI sets `SIGN_IDENTITY: "-"`, so it never runs the fixed branch (no SIGN_IDENTITY, `tools/package-macos.sh:98`); only a local build without it shows the fix.

`tools/package-macos.sh:77`: without SIGN_IDENTITY only the linker's signature on the binary remains, none on the bundle as a whole. On Apple silicon, Gatekeeper usually calls such a downloaded app 'damaged' instead of offering Open Anyway as the header comment describes: a .dmg made with `sh tools/package-macos.sh` on an M-series Mac and shared gives 'AbleCraft is damaged and can't be opened' with no Open Anyway (see #314).

**Fix:** When SIGN_IDENTITY is empty, ad-hoc sign the bundle (`codesign --force --deep -s - "$APP"`), as CI already does with SIGN_IDENTITY="-".

### - [x] 689. A Linux update can delete the program it has just installed when two paths name the same folder (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-20 17:05 UTC, on top of commit bbbea975. install.sh removes the old copy only when it isn't the same file as the new one ([ -ef ]): a link to the folder, or /home beside /var/home, named the new copy and removed it
- **To verify:** desktop::install_script_tests::an_update_through_another_path_keeps_the_program (Linux only, runs in the ubuntu test jobs: installs with --dir through a link, then --dir the folder itself; without the fix the program is gone. Not run against the old script here: the before/after run in WSL was refused by the safety check, as it deletes in WSL's /tmp)
- **Re-checked:** 2026-12-20 11:10 UTC, still present (`assets/linux/install.sh:295`): the paths are compared as text (medium review of part 8, commit `156ab2cb`)

`assets/linux/install.sh:145`: After copying the new binary into bin_dir the script runs `rm -f "$old_dir/ablecraft"` whenever the folder strings differ as text, so a symlinked path or /home versus /var/home (Fedora Atomic) counts as different. Example: first install with `--dir ~/Apps` where ~/Apps links to /data/Apps, later `--dir /data/Apps`: the new copy is removed and the menu entry points at nothing.

**Fix:** Skip the removal when `[ "$old_dir/ablecraft" -ef "$bin_dir/ablecraft" ]`, or compare folders resolved with `pwd -P`.

### - [x] 692. Installing on Linux from the source folder records Cargo.toml's base version and calls a newer build older (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 21:50 UTC, commit `77b511c` (high review of part 8, tools, build scripts and workflows)
- **Fixed:** 2026-12-20 19:03 UTC, on top of commit cabc7aaf. install.sh, run from the source folder with no VERSION file, takes the version from tools/version.sh (major.minor.<commits>, as the packages and the program count it) before falling back to Cargo.toml's base version
- **To verify:** desktop::install_script_tests::a_source_install_records_the_programs_version (Linux only, in the ubuntu test jobs: a source folder with two commits and Cargo.toml 1.2.0 records version=1.2.2; the old script recorded 1.2.0)
- **Re-checked:** 2026-12-20 11:10 UTC, still present (`assets/linux/install.sh:278`) (medium review of part 8, commit `156ab2cb`)

`assets/linux/install.sh:127`: Without a VERSION file the script takes Cargo.toml's version (e.g. 0.3.0), while release packages and the program use major.minor.<commit count> from tools/version.sh. Example: 0.3.1234 is installed from the tarball; installing a newer build from the source tree asks 'Replace it with the older 0.3.0?' and records version=0.3.0.

**Fix:** In the source folder use `sh "$here/tools/version.sh"` (run from $here) before falling back to Cargo.toml.

### - [x] 700. On macOS, a Set opened from Finder is lost when the running copy was started beside another or with ABLECRAFT_MULTI (#428's fix doesn't cover it) (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2026-12-17 22:58 UTC, commit `81db5c7` (check by hand of the findings not yet verified)
- **Fixed:** 2026-12-20 19:17 UTC, on top of commit c2fc5981. On macOS the Apple-event handler is installed on every path that opens a window, into single::own_intake: the intake claim gave the first copy, or one of the window's own for a copy beside another, started with ABLECRAFT_MULTI, or without the socket, so a Set opened from Finder opens in it instead of being dropped
- **To verify:** single::tests::a_window_without_a_listener_still_takes_opened_sets (the intake routing); the macOS CI jobs compile the wiring; on a Mac (try-out): start AbleCraft with ABLECRAFT_MULTI=1, double-click a .ablecraft file in Finder, and it opens

`src/main.rs:428-440`: the Apple-event handler (#428's fix) is installed only in the `single::Start::First` arm. A copy started with `ABLECRAFT_MULTI=1`, or a scripted launch running beside another copy (`Start::Beside`), never installs it. macOS hands a Set double-clicked in Finder to the app already running as an Apple event, so when only such a copy runs the open is dropped with nothing said.

**Fix:** install the handler on every path that opens a window, opening the Set in this window when there is no intake to send it to.
- **Re-checked 2026-12-20 21:20 UTC (validation of fix run 1, `6800a772`):** the intake routing is proven (`sender_into` dropping the intake fails the test) and the wiring is still at `src/main.rs:481`; opening a Set from Finder in a second copy still needs the Mac try-out.

### - [x] 1184. Uninstalling on Windows can delete every script the person wrote and saved, without saying so (High)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Right by reading; the text test `packaging_tests::uninstall_keeps_the_audio_sets_may_use` fails with either name taken out, and CI built the setup from this script. No uninstall was run: needs the 1184 try-out in docs/TRY-OUTS.md.
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The uninstaller's keep list has `Scripts` and `Default.ablecraft`, and its question names them.
- **To verify:** `packaging_tests::uninstall_keeps_the_audio_sets_may_use` (docs/TRY-OUTS.md for the installed copy)

`tools/ablecraft-setup.iss:189`: KeptAtUninstall does not list the new `Scripts` folder (added with #1045, `scripts_dir()` in src/scripteditor.rs), so RemoveSettings deletes it, along with the default Set `Default.ablecraft`. The question at line 233 only names settings, User Library and autosaves. Example: A person saves several .luau scripts from the Script window, later uninstalls a per-user install and answers Yes to 'Also remove AbleCraft's settings, User Library and autosaves?'. %APPDATA%\AbleCraft\Scripts is removed with DelTree and the scripts are lost for good.

**Fix:** Add 'Scripts' to KeptAtUninstall and to the list in the test `uninstall_keeps_the_audio_sets_may_use` (src/main.rs), or at least name the scripts and default Set in the question.

### - [x] 1187. Changing the install folder during a Windows update leaves the old AbleCraft behind for good (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Right by reading; the text test fails with the deletion or the same-folder check taken out, and CI built the setup. No install into another folder was run: needs the 1187 try-out in docs/TRY-OUTS.md.
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The setup remembers the earlier copy's folder at its start and, once the new files are in, removes that copy with its own uninstaller when it lay in another folder; a running copy there is asked to close.
- **To verify:** `packaging_tests::the_setup_takes_the_old_copy_from_another_folder_away` (docs/TRY-OUTS.md for the installed copy)

`tools/ablecraft-setup.iss:43`: The folder page is always shown, but nothing removes the program from the folder recorded in `InstallDir`; install.sh does this on Linux (#562). Example: Version 0.3.1200 is in C:\Apps\AbleCraft, and the 0.3.1210 setup is pointed at D:\Music\AbleCraft. The shared uninstall entry and shortcuts now name the new folder. The old program stays on disk, old pinned shortcuts still start it, and Windows' app list can no longer remove it.

**Fix:** After a successful install, when the old `InstallDir` is a different folder, run that folder's uninstaller silently before the new registry values are written, or delete its ablecraft.exe, ablecraft-cli.exe and uninstaller files.

### - [x] 1188. Uninstalling on Windows while AbleCraft is open leaves the program behind and can bring the settings back (Medium)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** Right by reading; the named marks are really held after `mark_running` and CI built the setup. The test still passes when `main` no longer calls `mark_running` (src/main.rs:354), as it calls it itself, and no uninstall was run: needs the 1188 try-out in docs/TRY-OUTS.md, and a check that `main` calls it.
- **Validation 2026-12-30 (separate reviewer), unproven:** Test `packaging_tests::the_uninstaller_asks_for_a_running_ablecraft_to_be_closed` now fails when `main` no longer calls `mark_running` first, so that gap is closed. No uninstall was run: needs the 1188 try-out in docs/TRY-OUTS.md (uninstall while AbleCraft is open).
- **Found:** 2026-12-30 13:36 UTC, commit `0d6b2dbd` (Cycle 14 medium review)
- **Fixed:** 2026-12-30 15:01 UTC. The program holds a named mark while it runs, and the uninstaller asks for it to be closed while the mark is there. 2026-12-30 16:56 UTC: The test also checks that `main` itself holds the names, as the first thing it does.
- **To verify:** `packaging_tests::the_uninstaller_asks_for_a_running_ablecraft_to_be_closed` (docs/TRY-OUTS.md for the installed copy)

`tools/ablecraft-setup.iss:56`: `CloseApplications` works only for the setup, not the uninstaller. The script has no `AppMutex` and no running check, and the app creates no named mutex. Example: A person uninstalls with AbleCraft open and says Yes to removing the settings. Windows can't delete the running ablecraft.exe, so it stays in the install folder. The settings are deleted under the open program, and `on_exit` (src/app.rs:8604) can write them back when it closes.

**Fix:** Create a named mutex in AbleCraft at start and name it in `AppMutex`, so the uninstaller asks the person to close AbleCraft first.

### - [x] 1305. Uninstalling on Windows can delete the script the person was still writing, although the question says their scripts are not touched (High)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** No Inno Setup here, so the setup itself was not compiled or run; the test only reads the script (it fails with the fix out). Needed: CI compiling the setup, then the try-out in docs/TRY-OUTS.md: script-draft.luau is still there after an uninstall with Yes. (GitHub's windows job in build 52856151831 compiled the changed setup script without errors; what is left is the try-out.)
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 20:35 UTC. `KeptAtUninstall` names `script-draft.luau`.
- **To verify:** `uninstall_keeps_the_audio_sets_may_use` (main.rs) reads the setup script; the uninstall itself is a row in docs/TRY-OUTS.md.

`tools/ablecraft-setup.iss:267`: KeptAtUninstall keeps the `Scripts` folder but not `script-draft.luau`, the unsaved script that src/scripteditor.rs (`draft_path`) keeps in the same AbleCraft folder. Example: A person writes a long script, closes AbleCraft without saving it (it is kept as a draft), then uninstalls a per-user install and answers Yes to removing the settings. The question promises 'nor your scripts', but RemoveSettings deletes %APPDATA%\AbleCraft\script-draft.luau and the script is lost.

**Fix:** Add 'script-draft.luau' to KeptAtUninstall and to the test `uninstall_keeps_the_audio_sets_may_use`.

### - [x] 1307. Moving the install to another folder can leave the old ablecraft-cli.exe behind without a word (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** No Inno Setup here, so the setup itself was not compiled or run; the test only reads the script (it fails with the fix out). Needed: CI compiling the setup, then the try-out: with ablecraft-cli running from the old folder, a newer setup into another folder asks to close it or names what is left. (GitHub's windows job in build 52856151831 compiled the changed setup script without errors; what is left is the try-out.)
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:14 UTC. Both programs of the old folder are asked to close, and the notice names each one that is still there. #1187's fix registered only the window's program. Inno Setup isn't on the computer the fix was made on, so the changed script was not compiled there
- **To verify:** `the_setup_takes_the_old_copy_from_another_folder_away` (main.rs), a setup built by CI, and the row in docs/TRY-OUTS.md

`tools/ablecraft-setup.iss:138`: Only the old folder's ablecraft.exe is registered to be closed (line 138), the result of deleting the cli at line 157 is ignored, and the 'couldn't be removed' notice at line 165 looks only for ablecraft.exe. Example: A terminal or an assistant is running C:\Apps\AbleCraft\ablecraft-cli.exe while the setup installs into D:\Music\AbleCraft. The old ablecraft.exe is removed, but the cli is locked and stays, so its folder stays too. No message appears, and the leftover cli now only says 'AbleCraft isn't beside it'.

**Fix:** Register the old ablecraft-cli.exe too, and show the notice when either file is still there.

### - [x] 1308. After a move to another folder, double-clicking a Set or the desktop shortcut can point at a program that is gone (Low)

- **Status:** Fixed, not yet verified
- **Validation 2026-12-30 (separate reviewer), unproven:** No Inno Setup here, so the setup itself was not compiled or run; the test only reads the script (it fails with the fix out). Needed: CI compiling the setup, then the try-out: moved with both boxes unticked, a Set and the desktop shortcut open the new copy. (GitHub's windows job in build 52856151831 compiled the changed setup script without errors; what is left is the try-out.)
- **Found:** 2026-12-30 19:20 UTC, commit `82bcaf2f` (Cycle 15 medium review)
- **Fixed:** 2026-12-30 22:14 UTC. The setup looks up, before it changes anything, whether the file type and the desktop shortcut open the copy it replaces; those that do are written for the new folder even with their boxes unticked. Not compiled here either (see #1307)
- **To verify:** `what_opened_the_old_copy_opens_the_new_one` (main.rs), a setup built by CI, and the row in docs/TRY-OUTS.md

`tools/ablecraft-setup.iss:156`: CurStepChanged deletes the old program, but the old `AbleCraft.Set` registry command and the desktop shortcut are rewritten only when their tasks are ticked this time. Example: The first install has 'Open .ablecraft Sets with AbleCraft' and the desktop shortcut ticked. The update picks a new folder and the person unticks both. The old ablecraft.exe is deleted, while HKCU\Software\Classes\AbleCraft.Set\shell\open\command and the shortcut still name it, so both fail with a missing program.

**Fix:** When the old copy is removed, also remove or repoint the file type entries and the desktop shortcut that still name the old folder.

### - [x] 1825. A licence file added to a vendored library that had none isn't built into the program until something else makes the build script run again (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:45 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. The build looks again when anything in the folder of a library without a licence file changes. Not when a loose licence is added to `vendor/` itself: Cargo would go through its 45,000 files at every build
- **To verify:** the test `packaging_tests::a_changed_licence_is_built_in`, extended; for the loose ones `packaging_tests::the_program_holds_every_licence`

`build.rs:130`: For a library without a licence, `licences` watches only its Cargo.toml, not its folder, and nothing watches `vendor/` itself for a new loose licence file. Many crates in `vendor/crates` have no licence file now, `accesskit` among them. Example: Someone adds the missing `vendor/crates/accesskit/LICENSE-MIT` and builds again. Cargo.lock and the crate's Cargo.toml are unchanged, so build.rs doesn't run, and `--licences` still lists accesskit under 'Libraries without a licence file of their own', without the text.

**Fix:** Also watch the top folder of each library without a licence, and `vendor/` for loose files without walking all of it (Cargo scans a watched folder in full), or compare a list of names.

### - [x] 1858. The Mac app says it runs on macOS 11, but its C++ code (Luau) is probably compiled for the build machine's macOS 15 (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. `.cargo/config.toml` sets MACOSX_DEPLOYMENT_TARGET 11.0 for everything compiled, Luau's C++ with it; tools/package-macos.sh reads the number there for the build and for the app's LSMinimumSystemVersion, and stops when it isn't there. The kept builds of GitHub's jobs already go by that file (tools/ci-cache.sh)
- **To verify:** the test `packaging_tests::the_macos_app_is_built_for_the_system_it_names`; on a Mac, `otool -l` on the app (docs/TRY-OUTS.md)

`tools/package-macos.sh:28`: Nothing in the repository sets MACOSX_DEPLOYMENT_TARGET, and without it the vendored cc crate takes the version from `xcrun --show-sdk-version` (vendor/crates/cc/src/lib.rs:5618). Line 59 still writes LSMinimumSystemVersion 11.0. Example: CI builds the .dmg on macos-15, so the Luau objects target 15.x and may use libc++ symbols that older systems lack. Someone on macOS 11 or 12 opens the app, which Info.plist allows, and it can stop at launch with a missing symbol instead of macOS saying that the system is too old.

**Fix:** Export MACOSX_DEPLOYMENT_TARGET=11.0 before the cargo builds, use the same value in the Info.plist, and add it to the cache key in tools/ci-cache.sh. To check: look at the minimum version with `otool -l` on the Luau objects and for 'was built for newer macOS version' linker warnings.

### - [x] 1859. An install into a new folder that stops half way is forgotten, and a later update makes a second copy (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. install.sh writes down where the program went as soon as it is there, before the old copy is removed and before icons, menu entry and file type can fail
- **To verify:** on Linux, `desktop::install_script_tests::an_install_that_stops_half_way_is_remembered` (the icons' folder can't be made: the next install and `--remove` know the new folder)

`assets/linux/install.sh:208`: With --dir, the old program is deleted on line 182, but the new folder is only written to install.conf on line 208, after the icons, the menu entry and the file type. Under `set -e` any failure in between ends the script first. Example: AbleCraft is installed in ~/.local/bin. `sh install.sh --dir ~/Apps` puts the program there and deletes the old one, then `mkdir` or `cp` for the icons fails because ~/.local/share/icons isn't writable or the disk is full. install.conf still names ~/.local/bin, so the next plain update installs there, and `--remove` leaves ~/Apps/ablecraft behind.

**Fix:** Write install.conf right after the new program is in place, before the old copy is removed.

### - [x] 1866. Unticking 'Open .ablecraft Sets with AbleCraft' in an update does nothing (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. The file type and the desktop shortcut are written for an unticked box only after a move to another folder; unticked in an update of the same folder, what the last install made is taken away (not by a silent update, where nobody saw the boxes)
- **To verify:** the test `packaging_tests::what_opened_the_old_copy_opens_the_new_one` goes by its text; GitHub's Windows job compiles it; running it: docs/TRY-OUTS.md

`tools/ablecraft-setup.iss:133`: `OpensSets` is also true whenever the earlier install opened Sets, even when the folder stays the same, although its comment gives a move to another folder as the reason. `WantsShortcut` on line 138 does the same for the desktop shortcut. Example: Someone installed with the file type ticked, runs a newer setup into the same folder and unticks it. The setup writes the file type again and Sets still open with AbleCraft.

**Fix:** Use the 'old install' half only when {app} differs from OldDir, and when a task is unticked in the same folder, remove what it had made.

### - [x] 1867. An AppImage or Linux archive made in WSL from a Windows checkout carries a menu entry with Windows line endings. .gitattributes fixes the endings of *.sh only, so with core.autocrlf on, assets/linux/ablecraft.desktop and ablecraft-mime.xml are checked out with CRLF (they are in this folder now) (Medium)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Everything in assets/linux/ has Unix line endings in every checkout (.gitattributes), and the two files here were checked out again. The Windows and macOS packages take nothing that minds them
- **To verify:** the test `packaging_tests::the_linux_files_have_unix_line_endings`; on Linux, `desktop-file-validate` (docs/TRY-OUTS.md)

`tools/package-appimage.sh:41`: Lines 41, 42 and 112 copy them as they are, and assets/linux/install.sh:195 does the same. Example: Someone runs build-linux.sh and package-appimage.sh in WSL on this folder. desktop-file-validate rejects lines that end in a carriage return, so appimagetool can stop with errors in the desktop file when it runs that validator. Otherwise the package ships an entry that breaks the desktop-entry format. CI builds on Linux with LF and doesn't show it.

**Fix:** Add `assets/linux/* text eol=lf` to .gitattributes and check the files out again. To check: run `desktop-file-validate` on the packed entry.

### - [x] 1868. One short network fault while fetching the packing tools fails the Linux job, and that commit then gets no release (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. Each download of the packing tools is tried again up to five times after a fault, with a limit on how long it may take. It is the only download the packaging makes
- **To verify:** the test `packaging_tests::a_fault_while_fetching_isnt_the_end` (a server that answers 503 first)

`tools/package-appimage.sh:69`: The `curl` call has no retry and no time limit, and CI keeps nothing of ~/.cache/ablecraft-tools, so both files are fetched on every run. Example: GitHub answers the appimagetool or runtime download with a 503 once. The script stops with 'couldn't be fetched' after the whole build, the linux job fails, and the release job, which needs every platform, is skipped. A stalled download holds the job until its 90-minute limit.

**Fix:** Add `--retry 5 --retry-all-errors --connect-timeout 20 --max-time 300`. The checksum still guards what arrives.

### - [x] 1869. A copy that fails half way leaves a partial `ablecraft.new` in the install folder, and `--remove` doesn't take it away (Low)

- **Status:** Fixed, not yet verified
- **Found:** 2027-01-01 06:51 UTC, commit `bdd3d5e2a` (Cycle 20 medium review)
- **Fixed:** 2027-01-02 09:33 UTC. A copy that fails, or is stopped by Ctrl+C, takes its part of the file with it, and `--remove` takes one left by an older install.sh
- **To verify:** on Linux, `desktop::install_script_tests::a_copy_that_fails_leaves_nothing` (a `cp` that writes a part and fails)

`assets/linux/install.sh:176`: `cp` writes it under `set -e` with no clean-up, and the remove branch only deletes that name when `ablecraft` is a folder. Example: The disk fills up while the program is copied to ~/.local/bin. The script ends with cp's error, the partial file keeps the disk full, and `sh install.sh --remove` says 'AbleCraft removed' while ~/.local/bin/ablecraft.new is still there.

**Fix:** Remove `ablecraft.new` when `cp` or `mv` fails, and delete it in `--remove` too.
