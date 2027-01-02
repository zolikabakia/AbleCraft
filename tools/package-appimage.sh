#!/bin/sh
# Makes dist/AbleCraft-<version>-<arch>.AppImage on Linux (x86_64 or aarch64, the machine's own),
# after build-linux.sh:
#   CARGO_TARGET_DIR=... sh tools/package-appimage.sh
# The AppImage holds the program, its desktop entry and its icons. The system's sound library
# (ALSA, libasound.so.2) is expected on the computer, as on every Linux desktop.
# Packing needs appimagetool (https://github.com/AppImage/appimagetool) and the AppImage runtime
# it puts at the front of the file (https://github.com/AppImage/type2-runtime). Give their paths
# in APPIMAGETOOL and APPIMAGE_RUNTIME, or each is fetched once into ~/.cache/ablecraft-tools and
# checked against its SHA-256 before it is used: appimagetool release 1.9.1 (the moving
# "continuous" build was fetched unchecked - #100) and the runtime of release 20251108 (the tool
# fetched the moving "continuous" runtime itself, unchecked - #939).
# To move on: change both versions and all four hashes (of the real files).
# It runs with --appimage-extract-and-run, so no FUSE is needed.
set -e
unset CDPATH
cd "$(dirname "$0")/.."
# (the version alone, whatever follows its closing quote, and none at all is an error - #107)
VERSION=$(sh tools/version.sh)
[ -n "$VERSION" ] || { echo "no version (sh tools/version.sh)" >&2; exit 1; }
BIN="${CARGO_TARGET_DIR:-target}/release/ablecraft"
[ -x "$BIN" ] || { echo "build first: sh build-linux.sh ($BIN is missing)" >&2; exit 1; }
# (the program packed is one built before: its version, the word after its name, is the packages' -
# commits made since the build gave them a newer one than the program inside has - #1400)
BUILT=$("$BIN" --version | sed -n 's/^AbleCraft \([^ ]*\).*/\1/p')
[ "$BUILT" = "$VERSION" ] || { echo "build first: sh build-linux.sh ($BIN is version ${BUILT:-unknown}, this is $VERSION)" >&2; exit 1; }
# (the machine's own architecture: x86_64 was assumed, and on aarch64 the tool wouldn't run or
# the file was misnamed - #312)
case "$(uname -m)" in
    x86_64|amd64) ARCH=x86_64 ;;
    aarch64|arm64) ARCH=aarch64 ;;
    *) echo "AppImages are made here for x86_64 and aarch64, not $(uname -m)" >&2; exit 1 ;;
esac
WORK=$(mktemp -d)
# (the app copy made here is taken away however the script ends - #112)
trap 'rm -rf "$WORK"' EXIT
APPDIR="$WORK/AbleCraft.AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications"
cp "$BIN" "$APPDIR/usr/bin/ablecraft"
strip "$APPDIR/usr/bin/ablecraft" 2>/dev/null || true
cp assets/linux/ablecraft.desktop "$APPDIR/usr/share/applications/ablecraft.desktop"
cp assets/linux/ablecraft.desktop "$APPDIR/ablecraft.desktop"
# the .ablecraft file type, for desktops that read it from the AppImage (or an integration tool)
# - #433
mkdir -p "$APPDIR/usr/share/mime/packages"
cp assets/linux/ablecraft-mime.xml "$APPDIR/usr/share/mime/packages/ablecraft-mime.xml"
for size in 16x16 22x22 24x24 32x32 48x48 64x64 128x128 256x256 512x512; do
    mkdir -p "$APPDIR/usr/share/icons/hicolor/$size/apps"
    cp "assets/icon/hicolor/$size/apps/ablecraft.png" "$APPDIR/usr/share/icons/hicolor/$size/apps/ablecraft.png"
done
cp assets/icon/hicolor/256x256/apps/ablecraft.png "$APPDIR/ablecraft.png"
cp assets/icon/hicolor/256x256/apps/ablecraft.png "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/ablecraft" "$@"
EOF
chmod +x "$APPDIR/AppRun"
# fetch_checked NAME URL SHA256 DEST: DEST, fetched once and kept only when its SHA-256 is the
# one given (a kept copy is used again only when it still matches); else nothing is left and the
# script stops. Every download the packing needs goes through this.
fetch_checked() {
    if [ -f "$4" ] && [ "$(sha256sum "$4" | cut -d' ' -f1)" = "$3" ]; then
        return 0
    fi
    mkdir -p "$(dirname "$4")"
    echo "fetching $1 (once) into $(dirname "$4")"
    rm -f "$4.part"
    # (tried again after a fault, and never waited for without end: one 503 from GitHub failed the whole
    # job, and the commit got no release - #1868)
    curl -fsSL --retry 5 --retry-all-errors --connect-timeout 20 --max-time 300 -o "$4.part" "$2" || { rm -f "$4.part"; echo "$1 couldn't be fetched" >&2; exit 1; }
    GOT=$(sha256sum "$4.part" | cut -d' ' -f1)
    if [ "$GOT" != "$3" ]; then
        rm -f "$4.part" "$4"
        echo "$1's download doesn't match its known SHA-256 ($GOT, not $3): not used" >&2
        exit 1
    fi
    mv "$4.part" "$4"
}
CACHE="$HOME/.cache/ablecraft-tools"
TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ]; then
    APPIMAGETOOL_VERSION=1.9.1
    case "$ARCH" in
        x86_64) WANT=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 ;;
        aarch64) WANT=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158 ;;
    esac
    TOOL="$CACHE/appimagetool-$APPIMAGETOOL_VERSION-$ARCH.AppImage"
    fetch_checked "appimagetool $APPIMAGETOOL_VERSION" "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-$ARCH.AppImage" "$WANT" "$TOOL"
    chmod +x "$TOOL"
fi
# (the runtime too, also when the tool came from outside: given, the tool fetches none itself)
RUNTIME="${APPIMAGE_RUNTIME:-}"
if [ -z "$RUNTIME" ]; then
    RUNTIME_TAG=20251108
    case "$ARCH" in
        x86_64) RUNTIME_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
        aarch64) RUNTIME_SHA=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
    esac
    RUNTIME="$CACHE/runtime-$RUNTIME_TAG-$ARCH"
    fetch_checked "the AppImage runtime $RUNTIME_TAG" "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_TAG/runtime-$ARCH" "$RUNTIME_SHA" "$RUNTIME"
fi
mkdir -p dist
OUT="dist/AbleCraft-$VERSION-$ARCH.AppImage"
ARCH=$ARCH "$TOOL" --appimage-extract-and-run --no-appstream --runtime-file "$RUNTIME" "$APPDIR" "$OUT"
echo "made $OUT"
# the installing download: the program with install.sh, which installs it for this user, finds
# an earlier install and updates it in place, and can be told where to put it (#342)
PKG="AbleCraft-$VERSION-linux-$ARCH"
mkdir -p "$WORK/$PKG/assets/linux" "$WORK/$PKG/assets/icon"
cp "$BIN" "$WORK/$PKG/ablecraft"
strip "$WORK/$PKG/ablecraft" 2>/dev/null || true
cp assets/linux/install.sh "$WORK/$PKG/install.sh"
cp assets/linux/ablecraft.desktop assets/linux/ablecraft-mime.xml "$WORK/$PKG/assets/linux/"
cp -R assets/icon/hicolor "$WORK/$PKG/assets/icon/"
echo "$VERSION" > "$WORK/$PKG/VERSION"
cat > "$WORK/$PKG/README.txt" <<EOF
AbleCraft $VERSION for Linux ($ARCH)

Install (or update an earlier install):   sh install.sh
Install into a folder of your choice:    sh install.sh --dir ~/Apps/AbleCraft
Remove:                                  sh install.sh --remove

Your settings, library and Sets are kept on update and remove.
EOF
tar -C "$WORK" -czf "dist/$PKG.tar.gz" "$PKG"
echo "made dist/$PKG.tar.gz"
# the manual as a PDF, for the release page (written by the program itself)
if "$BIN" --docs "$WORK/docs" >/dev/null && [ -f "$WORK/docs/AbleCraft-Manual.pdf" ]; then
    cp "$WORK/docs/AbleCraft-Manual.pdf" "dist/AbleCraft-$VERSION-Manual.pdf"
    echo "made dist/AbleCraft-$VERSION-Manual.pdf"
elif [ -n "${REQUIRE_MANUAL:-}" ]; then
    # (the release notes promise the manual: with REQUIRE_MANUAL set - as CI does - no PDF fails
    # the build, rather than a release coming out without it - #734)
    echo "the manual PDF couldn't be written, and REQUIRE_MANUAL is set" >&2
    exit 1
else
    echo "the manual PDF couldn't be written (the packages are made)" >&2
fi
