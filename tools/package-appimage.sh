#!/bin/sh
# Makes dist/AbleCraft-<version>-x86_64.AppImage on Linux, after build-linux.sh:
#   CARGO_TARGET_DIR=... sh tools/package-appimage.sh
# The AppImage holds the program, its desktop entry and its icons. The system's sound library
# (ALSA, libasound.so.2) is expected on the computer, as on every Linux desktop.
# Packing needs appimagetool (https://github.com/AppImage/appimagetool). Give its path in
# APPIMAGETOOL, or it is fetched once into ~/.cache/ablecraft-tools (the official release).
# It runs with --appimage-extract-and-run, so no FUSE is needed.
set -e
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
BIN="${CARGO_TARGET_DIR:-target}/release/ablecraft"
[ -x "$BIN" ] || { echo "build first: sh build-linux.sh ($BIN is missing)" >&2; exit 1; }
WORK=$(mktemp -d)
APPDIR="$WORK/AbleCraft.AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications"
cp "$BIN" "$APPDIR/usr/bin/ablecraft"
strip "$APPDIR/usr/bin/ablecraft" 2>/dev/null || true
cp assets/linux/ablecraft.desktop "$APPDIR/usr/share/applications/ablecraft.desktop"
cp assets/linux/ablecraft.desktop "$APPDIR/ablecraft.desktop"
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
TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ]; then
    TOOL="$HOME/.cache/ablecraft-tools/appimagetool-x86_64.AppImage"
    if [ ! -x "$TOOL" ]; then
        mkdir -p "$(dirname "$TOOL")"
        echo "fetching appimagetool (once) into $(dirname "$TOOL")"
        curl -fsSL -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
        chmod +x "$TOOL"
    fi
fi
mkdir -p dist
OUT="dist/AbleCraft-$VERSION-x86_64.AppImage"
ARCH=x86_64 "$TOOL" --appimage-extract-and-run --no-appstream "$APPDIR" "$OUT"
echo "made $OUT"
