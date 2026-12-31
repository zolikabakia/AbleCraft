# Building AbleCraft

AbleCraft is plain Rust, and everything it needs to build is inside this `app` folder - nothing
comes from another project's folder, from the internet or from a shared Cargo cache:

| What | Where |
|---|---|
| AbleCraft's own code | `src/` |
| The manual, its pictures, the Feature Showcase | `docs/`, `docs/images/`, `demo/` (built into the program) |
| The borrowed SoundCraft sound engine and plug-in hosts (MIT / Apache-2.0) | `vendor/soundcraft-dsp`, `vendor/soundcraft-clap-host`, `vendor/soundcraft-vst3-host` |
| Every third-party library, for Windows, Linux and macOS (about 630 crates, including storytold's egui and winit from git) | `vendor/crates/` |
| craft-libs (storytold, MIT / Apache-2.0): about 20 of its crates are linked in as path dependencies - see `docs/CRAFT-LIBS-REFACTOR.md` | `vendor/craft-libs` (keep the folder whole: its crates take their version and licence from its root `Cargo.toml`, and five third-party crates it changed - `linesweeper`, `skrifa`, `simplecss`, `usvg`, `kurbo` - are built from its own `vendor/`, named in `[patch.crates-io]`) |
| craft-libs' audio maths crate, a copy kept only for its FFT, with a one-line change (`VENDORED.md`) | `vendor/craft-audio-dsp` |
| The exact versions | `Cargo.lock` |
| "Use `vendor/crates`, not the internet" (also for the two git sources) | `.cargo/config.toml` |

So building needs no internet:

```
cargo build --release --offline --locked
```

The program is then `target/release/ablecraft` (`ablecraft.exe` on Windows).

Checked in round 164: this folder was copied (without `target/`) somewhere else and built there
with an empty Cargo home, offline and locked - it built; the Linux set of libraries (ALSA sound,
Wayland and X11 windows, the file dialogs) resolves from `vendor/crates` too, and every file the
code builds in is found with its exact letter case (Linux tells `Docs` from `docs`).

## Packing it for a repository

`build-files.txt` is the list the repo packer copies into the repository. Everything the build
reads must be on it - `src/`, `docs/` (the manual is built into the program), `assets/`,
`vendor/`, `build.rs`, `.cargo/config.toml`, `Cargo.toml`, `Cargo.lock` - and a test
(`the_packing_list_holds_everything_the_build_reads`) fails when something the code builds in
is missing from it. Checked in round 167: the listed files committed to Git, cloned fresh onto
Fedora 44's own disk and built there with `build-linux.sh` (an earlier list without `docs/`
made a repository that didn't build).

## Dependencies already declared

`Cargo.toml` already lists everything the code uses. Among them:
- `midir` (MIDI keyboards and controllers, `src/midi_in.rs` and `src/midi_out.rs`) and `cpal`
  (audio);
- `flate2` and `roxmltree` (Sets and presets from the original);
- `vendor/craft-audio-dsp`;
- craft-libs' crates, as path dependencies into `vendor/craft-libs`:
  - sound and files: `craft-audio`, `craft-midi`, `craft-sf2`, `craft-atomic`, `craft-settings`,
    `craft-browse`;
  - the interface runtime: `craft-ui-contract`, `craft-window`, `craft-host`, `craft-theme`;
  - commands, menus and dialogs: `craft-keymap`, `craft-menu`, `craft-dialogs` (the file
    dialogs), `craft-quit`, `craft-ui`, `craft-ui-panels`;
  - the control channel and the assistant server: `craft-automation`, `craft-mcp-server`,
    `craft-http-server`.

There is nothing to `cargo add`. If a build says a crate such as `midir` isn't
declared, the copy being built has an older `Cargo.toml` (or no `vendor/crates` and
`.cargo/config.toml` beside it): copy the whole `app` folder again.

## Is this copy current and complete?

A build that stops with `cannot find module or crate midir` in `src/midi_in.rs` is building an
old copy of the folder: the current `Cargo.toml` declares `midir`. Quick checks, run in the
`app` folder:

```
grep -n '^midir' Cargo.toml                   # should print a line: midir = "0.11"
grep -n 'SysexAndActiveSense' src/midi_in.rs  # should print a line (old copies say Ignore::All)
ls src/midi_out.rs src/als.rs BUILDING.md     # all three should exist
ls vendor                                     # crates beside the three soundcraft-... folders
```

If any of them fails, copy the whole `app` folder again (with `vendor/` and `.cargo/`).

### If a vendored crate is missing files

`cargo test` runs `every_vendored_crate_is_whole`, which names any file a crate's
`.cargo-checksum.json` lists but the folder lacks. On 2026-11-29 the WSL Fedora build stopped with
`failed to calculate checksum of: vendor/crates/cc/src/target/llvm.rs`: that folder (named like
build output, so a copy tool had skipped it) was gone, while Windows kept building from its cache.
It was put back from Cargo's own cache (`~/.cargo/registry/src/*/cc-1.11.2/src/target`) with the
checksums matching. When copying this folder, never skip folders named `target` inside `vendor/`.

### If `vendor/crates` seems to be missing

When this folder sits on a Windows (NTFS) drive opened from Linux and `ls vendor` doesn't show
`crates`:

- **Windows' Fast Startup** leaves the drive half-shut (hibernated); Linux then sees it as it
  was at an earlier shutdown, or read-only. Turn Fast Startup off (Control Panel > Power Options
  > Choose what the power buttons do > untick "Turn on fast startup"), or choose Restart rather
  than Shut down before switching, so Linux sees the latest files.
- **NTFS compression**: this folder is kept NTFS-compressed on Windows (the owner's setting).
  The Linux `ntfs3` driver and `ntfs-3g` both read compressed files; an older or read-only
  driver that doesn't would show folders as empty or unreadable.

As a last resort, with internet: rename `.cargo/config.toml` (Cargo then downloads the same
locked versions instead of reading `vendor/crates`), build, and rename it back.

## Linux

The audio and MIDI crates talk to ALSA, and the windows and file dialogs to the desktop, through
their system libraries. Install the development packages first:

- Debian / Ubuntu: `sudo apt install build-essential pkg-config libasound2-dev libgtk-3-dev libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev`
- Fedora: `sudo dnf install gcc gcc-c++ pkgconf-pkg-config alsa-lib-devel gtk3-devel libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXrandr-devel libXi-devel mesa-libGL-devel`
- Arch: `sudo pacman -S base-devel pkgconf alsa-lib gtk3 libxkbcommon wayland libx11 libxcursor libxrandr libxi mesa`

Then `sh build-linux.sh` - it checks that `vendor/crates`, the C and C++ compilers and the ALSA
files are there (and says which is missing), then builds offline and locked.

The C++ compiler builds Luau, the language of the Script window (vendored as `luau0-src`, with
`mlua` running it): Debian and Ubuntu's `build-essential` and Arch's `base-devel` have it; Fedora
needs `gcc-c++` beside `gcc`. Checked on 2026-12-29 in WSL Fedora 44 (g++ 16.2): `mlua` with Luau
built offline and locked from this folder.

Tested on Fedora 44 (round 166, Fedora's own Rust 1.100 and the packages above): this folder,
as it is, built with `build-linux.sh` in about 7 minutes with no errors or warnings, all 256
tests passed, a Set rendered to a WAV file and the window opened and drew like on Windows.

A missing `libasound2-dev` / `alsa-lib-devel` shows up as a failed build of `alsa-sys`
(which `midir` and `cpal` use), not as a problem in AbleCraft's own code.

### The app menu and the icon

After building, put AbleCraft into the desktop's app menu with its icon (for your user, no
root needed):

```
sh assets/linux/install.sh            # install or update
sh assets/linux/install.sh --remove   # take it out again
```

It copies the program to `~/.local/bin/ablecraft`, the icon in every size to
`~/.local/share/icons/hicolor/<size>/apps/ablecraft.png` and the menu entry to
`~/.local/share/applications/ablecraft.desktop`. The window's app id is `ablecraft`, so the
desktop (GNOME, KDE, and others on Wayland or X11) shows that icon in the dock, the task
switcher and the menu. The program also carries the icon itself, for desktops that take it
from the window.

## macOS

Install the Xcode command-line tools (`xcode-select --install`); nothing else is needed (their
clang++ builds Luau, the Script window's language).

## Windows

Install Rust with the MSVC toolchain (the Visual Studio Build Tools); nothing else is needed (its
C++ compiler builds Luau, the Script window's language).

## Packages to hand out

**The version** (`<version>` below, and what About and the installers show) changes by itself:
major.minor from `Cargo.toml` (`0.3`), then the number of commits in the history, so every new
commit on `main` is a higher version (`0.3.144`, `0.3.145`, ...) and the installers see it as an
update. `sh tools/version.sh` prints it; `build.rs` works out the same for the program. Raise
major.minor in `Cargo.toml` for a bigger step. Setting `ABLECRAFT_VERSION` overrides it, and a copy
without its git history (or a shallow clone) gets the plain `Cargo.toml` version.

Each script writes into `dist/`:

| System | Command | Result |
|---|---|---|
| Windows (Git Bash) | `sh tools/package-windows.sh` | `AbleCraft-<version>-windows-x64.exe`: one file, with the manual, sounds and demos inside |
| Windows installer | made by `sh tools/package-windows.sh` too when Inno Setup 6 (ISCC) is installed | `AbleCraft-<version>-windows-x64-setup.exe`: installs for this user (or all users), finds an earlier install and asks before updating it in place, remembers where it went (`HKCU\Software\AbleCraft`), closes a running AbleCraft first, adds the Start menu entry and the .ablecraft file type, and its uninstaller keeps the settings unless asked (`tools/ablecraft-setup.iss`) |
| Linux | `sh build-linux.sh`, then `sh tools/package-appimage.sh` | `AbleCraft-<version>-x86_64.AppImage` (or `-aarch64`): the program, its desktop entry, its file type and icons. It needs the system's ALSA library, which every Linux desktop has, and glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later): the releases are built on Ubuntu 22.04 for that; one built on a newer system needs that system's glibc. Packing uses `appimagetool`, fetched once into `~/.cache/ablecraft-tools` unless `APPIMAGETOOL` names one |
| macOS (only on a Mac) | `sh tools/package-macos.sh` (`UNIVERSAL=1` for Apple silicon and Intel in one) | `AbleCraft-<version>-macos.dmg`: `AbleCraft.app` with its icon and the `.ablecraft` and `.als` file types, beside a shortcut to Applications. It is signed only when `SIGN_IDENTITY` names a Developer ID certificate |

`tools/single-instance-check.py <program>` checks that a second launch hands its Set to the running AbleCraft (Windows and Linux; a window opens for a few seconds). `tools/linux-feature-check.sh` runs the newer features (the MCP server, the log, the demo, every export format, the stress test, the window) on a Linux build.

## Third-party plug-ins

AbleCraft looks for VST3 and CLAP plug-ins in each system's usual folders and in any folders
added in Preferences > Plug-Ins. Building doesn't need any plug-ins.
