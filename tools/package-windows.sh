#!/bin/sh
# Makes dist/AbleCraft-<version>-windows-x64.exe on Windows (Git Bash): the release program,
# one file with its icon built in, nothing else needed (the manual, sounds and demo are inside).
# With Inno Setup's ISCC there (or named in ISCC), also the installer,
# dist/AbleCraft-<version>-windows-x64-setup.exe (tools/ablecraft-setup.iss - #342).
#   sh tools/package-windows.sh
set -e
unset CDPATH
cd "$(dirname "$0")/.."
# (the version alone, whatever follows its closing quote, and none at all is an error - #107)
VERSION=$(sh tools/version.sh)
[ -n "$VERSION" ] || { echo "no version (sh tools/version.sh)" >&2; exit 1; }
cargo build --release --offline --locked
mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}/release/ablecraft.exe" "dist/AbleCraft-$VERSION-windows-x64.exe"
echo "made dist/AbleCraft-$VERSION-windows-x64.exe"
# (and the console program for the command-line modes, named so it finds the one beside it - #839)
cp "${CARGO_TARGET_DIR:-target}/release/ablecraft-cli.exe" "dist/AbleCraft-$VERSION-windows-x64-cli.exe"
echo "made dist/AbleCraft-$VERSION-windows-x64-cli.exe"
ISCC_EXE="${ISCC:-}"
[ -n "$ISCC_EXE" ] || ISCC_EXE=$(command -v iscc || command -v ISCC || true)
[ -n "$ISCC_EXE" ] || [ ! -x "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" ] || ISCC_EXE="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
if [ -n "$ISCC_EXE" ]; then
    # (Windows' version resource takes numbers only: a pre-release's "-beta.1" is left out of
    # it - #558)
    "$ISCC_EXE" //Q "//DAppVersion=$VERSION" "//DNumVersion=${VERSION%%[-+]*}" "//DAppExe=$(cygpath -w "$PWD/dist/AbleCraft-$VERSION-windows-x64.exe")" "//DAppCli=$(cygpath -w "$PWD/dist/AbleCraft-$VERSION-windows-x64-cli.exe")" "//DOutDir=$(cygpath -w "$PWD/dist")" tools/ablecraft-setup.iss
    echo "made dist/AbleCraft-$VERSION-windows-x64-setup.exe"
elif [ -n "${REQUIRE_INSTALLER:-}" ]; then
    # (a release promises the setup: with no Inno Setup the build fails rather than going out
    # without it - #561)
    echo "no Inno Setup (ISCC), and REQUIRE_INSTALLER is set: the installer can't be made" >&2
    exit 1
else
    echo "no Inno Setup (ISCC): the installer isn't made, only the program"
fi
