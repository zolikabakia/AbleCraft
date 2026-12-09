#!/bin/sh
# Installs AbleCraft for this user (no root needed): the program, its app-menu entry, its icons
# and the .ablecraft file type. Run it from the unpacked Linux download (or from the source
# folder after `cargo build --release --offline`):
#   sh install.sh                    install, or update the AbleCraft installed before
#   sh install.sh --dir FOLDER       install the program into FOLDER (remembered for updates)
#   sh install.sh --remove           take it out again (settings and Sets stay)
# An earlier install is found from what the last install wrote down: its version is said, the
# update asks before replacing it (or reinstalling or going back to an older one), and the program
# goes where it went last time unless --dir says otherwise (#342).
set -e

here="$(cd "$(dirname "$0")" && pwd)"
# (the source folder keeps this script in assets/linux; the download keeps it at its top)
[ -f "$here/assets/linux/ablecraft.desktop" ] || here="$(cd "$here/../.." && pwd)"
apps_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons_dir="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"
mime_dir="${XDG_DATA_HOME:-$HOME/.local/share}/mime"
# where the last install went and which version it was
state="${XDG_CONFIG_HOME:-$HOME/.config}/AbleCraft/install.conf"

refresh() {
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons_dir" 2>/dev/null || true
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$apps_dir" 2>/dev/null || true
    command -v update-mime-database >/dev/null 2>&1 && update-mime-database "$mime_dir" 2>/dev/null || true
}

# the last install's folder and version (empty when there was none)
old_dir=""
old_version=""
if [ -f "$state" ]; then
    old_dir=$(sed -n 's/^dir=//p' "$state" | head -1)
    old_version=$(sed -n 's/^version=//p' "$state" | head -1)
fi

ask() {
    # (no terminal to answer from: yes, as a script running it means it)
    [ -t 0 ] || return 0
    printf '%s [y/N] ' "$1"
    read -r a
    case "$a" in y|Y|yes|Yes) return 0 ;; *) return 1 ;; esac
}

if [ "$1" = "--remove" ]; then
    rm -f "${old_dir:-$HOME/.local/bin}/ablecraft" "$apps_dir/ablecraft.desktop" "$mime_dir/packages/ablecraft-mime.xml"
    for d in "$icons_dir"/*/apps; do
        rm -f "$d/ablecraft.png"
    done
    rm -f "$state"
    refresh
    echo "AbleCraft removed (your settings, library and Sets are still there)."
    exit 0
fi

bin_dir="${old_dir:-$HOME/.local/bin}"
if [ "$1" = "--dir" ]; then
    [ -n "$2" ] || { echo "--dir needs a folder" >&2; exit 1; }
    mkdir -p "$2"
    bin_dir="$(cd "$2" && pwd)"
fi

# the program: the download's, or the source folder's build
binary="$here/ablecraft"
[ -x "$binary" ] || binary="$here/target/release/ablecraft"
if [ ! -x "$binary" ]; then
    echo "No AbleCraft program next to this script, nor a build at $here/target/release - build it first: cargo build --release --offline" >&2
    exit 1
fi
version=""
[ -f "$here/VERSION" ] && version=$(head -1 "$here/VERSION")
[ -n "$version" ] || version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$here/Cargo.toml" 2>/dev/null | head -1)

# an earlier install: said, and asked about
if [ -n "$old_version" ] && [ -n "$version" ]; then
    older=$(printf '%s\n%s\n' "${old_version%%-*}" "${version%%-*}" | sort -V | head -1)
    if [ "$old_version" = "$version" ]; then
        ask "AbleCraft $version is installed already ($old_dir). Install it again?" || exit 0
    elif [ "$older" = "${old_version%%-*}" ]; then
        ask "Update AbleCraft $old_version to $version (in $bin_dir)? Your settings, library and Sets stay as they are." || exit 0
    else
        ask "A newer AbleCraft ($old_version) is installed. Replace it with the older $version?" || exit 0
    fi
    # (moved with --dir: the old copy goes)
    if [ -n "$old_dir" ] && [ "$old_dir" != "$bin_dir" ]; then
        rm -f "$old_dir/ablecraft"
    fi
fi

mkdir -p "$bin_dir"
# (a running copy keeps the old file open: it is replaced, not written over)
cp "$binary" "$bin_dir/ablecraft.new"
mv -f "$bin_dir/ablecraft.new" "$bin_dir/ablecraft"

# the icon in every size (the desktop picks the one it needs)
for size_dir in "$here"/assets/icon/hicolor/*; do
    size="$(basename "$size_dir")"
    mkdir -p "$icons_dir/$size/apps"
    cp "$size_dir/apps/ablecraft.png" "$icons_dir/$size/apps/ablecraft.png"
done

# the menu entry, pointing at the installed program (works even when the folder isn't on PATH)
mkdir -p "$apps_dir"
sed "s|^Exec=ablecraft|Exec=$bin_dir/ablecraft|" "$here/assets/linux/ablecraft.desktop" > "$apps_dir/ablecraft.desktop"
chmod 644 "$apps_dir/ablecraft.desktop"

# the .ablecraft file type, so double-clicking a Set opens it with AbleCraft (#433)
mkdir -p "$mime_dir/packages"
cp "$here/assets/linux/ablecraft-mime.xml" "$mime_dir/packages/ablecraft-mime.xml"

# where it went and which version, for the next update
mkdir -p "$(dirname "$state")"
printf 'dir=%s\nversion=%s\n' "$bin_dir" "$version" > "$state"

refresh
echo "AbleCraft ${version:+$version }is in the app menu with its icon (program: $bin_dir/ablecraft)."
