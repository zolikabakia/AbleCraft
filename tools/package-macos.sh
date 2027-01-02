#!/bin/sh
# Makes dist/AbleCraft-<version>-macos.dmg on a Mac (Apple's tools - the linker, sips, iconutil,
# hdiutil - exist only there; a .dmg can't be made on Windows or Linux):
#   sh tools/package-macos.sh            # this Mac's processor
#   UNIVERSAL=1 sh tools/package-macos.sh  # Apple silicon and Intel in one (needs both targets:
#                                          # rustup target add aarch64-apple-darwin x86_64-apple-darwin)
# Needs Rust and the Xcode command-line tools (xcode-select --install). The app is not signed
# unless SIGN_IDENTITY names a "Developer ID Application" certificate in the keychain. An
# unsigned app is blocked the first time; on macOS 15 and later open it once, then in System
# Settings > Privacy & Security click Open Anyway beside AbleCraft's name (right-click > Open no
# longer does it - #314). On older macOS, right-click > Open works.
set -e
unset CDPATH
cd "$(dirname "$0")/.."
# (the version alone, whatever follows its closing quote, and none at all is an error - #107)
VERSION=$(sh tools/version.sh)
[ -n "$VERSION" ] || { echo "no version (sh tools/version.sh)" >&2; exit 1; }
# (Apple allows up to three numbers: a pre-release's "-beta.1" or build's "+..." is left out of
# the bundle's version - #435)
BUNDLE_VERSION=${VERSION%%[-+]*}
# (the oldest macOS it runs on, as .cargo/config.toml has it for the build: said in the app as well, so
# an older system says so instead of starting it - #1858)
MIN_MACOS=$(sed -n 's/^MACOSX_DEPLOYMENT_TARGET *= *"\([0-9.]*\)".*/\1/p' .cargo/config.toml)
[ -n "$MIN_MACOS" ] || { echo "no MACOSX_DEPLOYMENT_TARGET in .cargo/config.toml" >&2; exit 1; }
export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
T="${CARGO_TARGET_DIR:-target}"
if [ -n "$UNIVERSAL" ]; then
    cargo build --release --offline --locked --target aarch64-apple-darwin
    cargo build --release --offline --locked --target x86_64-apple-darwin
    BIN="$T/ablecraft-universal"
    lipo -create -output "$BIN" "$T/aarch64-apple-darwin/release/ablecraft" "$T/x86_64-apple-darwin/release/ablecraft"
else
    cargo build --release --offline --locked
    BIN="$T/release/ablecraft"
fi
WORK=$(mktemp -d)
# (the app copy made here is taken away however the script ends - #112)
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/AbleCraft.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/ablecraft"
# the icon: every size Apple asks for, from AbleCraft's own picture
ICONSET="$WORK/ablecraft.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
    sips -z $s $s assets/icon/ablecraft.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
    d=$((s * 2))
    sips -z $d $d assets/icon/ablecraft.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/ablecraft.icns"
cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>AbleCraft</string>
    <key>CFBundleDisplayName</key><string>AbleCraft</string>
    <key>CFBundleIdentifier</key><string>app.ablecraft.AbleCraft</string>
    <key>CFBundleVersion</key><string>$BUNDLE_VERSION</string>
    <key>CFBundleShortVersionString</key><string>$BUNDLE_VERSION</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleExecutable</key><string>ablecraft</string>
    <key>CFBundleIconFile</key><string>ablecraft</string>
    <key>LSMinimumSystemVersion</key><string>$MIN_MACOS</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>AbleCraft records from your audio input.</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>AbleCraft Set</string>
            <key>CFBundleTypeExtensions</key><array><string>ablecraft</string></array>
            <key>CFBundleTypeRole</key><string>Editor</string>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Live Set</string>
            <key>CFBundleTypeExtensions</key><array><string>als</string></array>
            <key>CFBundleTypeRole</key><string>Viewer</string>
        </dict>
    </array>
</dict>
</plist>
EOF
if [ -n "$SIGN_IDENTITY" ]; then
    # the hardened runtime blocks the microphone unless the app asks for audio input here
    # (without it recording is silent and macOS never shows the permission prompt); and its
    # library validation admits only Apple's and the app's own team's code, so third-party
    # plug-ins (VST3, CLAP, AU signed by their makers) would be refused without the
    # library-validation key; and it refuses memory made executable at runtime, which plug-ins
    # that compile code as they run (scripting engines, some synths) need: without the JIT keys
    # they failed or crashed AbleCraft (#733). CI signs this way too, with the ad-hoc identity "-".
    cat > "$WORK/entitlements.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.security.device.audio-input</key><true/>
    <key>com.apple.security.cs.disable-library-validation</key><true/>
    <key>com.apple.security.cs.allow-jit</key><true/>
    <key>com.apple.security.cs.allow-unsigned-executable-memory</key><true/>
</dict>
</plist>
EOF
    codesign --force --deep --options runtime --entitlements "$WORK/entitlements.plist" \
        --sign "$SIGN_IDENTITY" "$APP"
    # (the signed app is checked for every key: one missing is a build that fails, not a
    # release whose plug-ins break)
    signed=$(codesign -d --entitlements - "$APP" 2>/dev/null || true)
    for key in device.audio-input cs.disable-library-validation cs.allow-jit cs.allow-unsigned-executable-memory; do
        case "$signed" in
            *"com.apple.security.$key"*) ;;
            *) echo "The signed app lacks the entitlement com.apple.security.$key" >&2; exit 1 ;;
        esac
    done
else
    # (no identity - a build by hand: the bundle as a whole is still signed ad hoc, without the
    # hardened runtime - with only the linker's signature on the binary, Apple silicon calls a
    # downloaded copy "damaged" and offers no Open Anyway - #567)
    codesign --force --deep --sign - "$APP"
fi
# the disk image: the app beside a shortcut to Applications, to drag it across
STAGE="$WORK/stage"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
mkdir -p dist
OUT="dist/AbleCraft-$VERSION-macos.dmg"
# (hdiutil now and then says "Resource busy" while the system still looks at the new files: tried
# again a few times before giving up - #432)
# (the image gets a size of its own, the files plus room to spare: hdiutil's own estimate came out
# too small for the Intel program - #1211. UDZO packs the empty space away)
SIZE_MB=$(($(du -sm "$STAGE" | cut -f1) + 64))
tries=0
until hdiutil create -volname "AbleCraft" -size "${SIZE_MB}m" -srcfolder "$STAGE" -ov -format UDZO "$OUT"; do
    tries=$((tries + 1))
    if [ "$tries" -ge 5 ]; then
        echo "hdiutil failed $tries times" >&2
        df -h "$WORK" dist >&2
        exit 1
    fi
    echo "hdiutil failed; trying again in 5 s ($tries of 5)" >&2
    sleep 5
done
echo "made $OUT"
