#!/bin/sh
# Puts AbleCraft into the desktop's app menu with its icon (for this user only; no root needed).
# Run from the app folder after `cargo build --release --offline`:
#   sh assets/linux/install.sh            install (or update)
#   sh assets/linux/install.sh --remove   take it out again
set -e

here="$(cd "$(dirname "$0")/../.." && pwd)"
bin_dir="$HOME/.local/bin"
apps_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
icons_dir="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"

refresh() {
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons_dir" 2>/dev/null || true
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$apps_dir" 2>/dev/null || true
}

if [ "$1" = "--remove" ]; then
    rm -f "$bin_dir/ablecraft" "$apps_dir/ablecraft.desktop"
    for d in "$icons_dir"/*/apps; do
        rm -f "$d/ablecraft.png"
    done
    refresh
    echo "AbleCraft removed from the app menu."
    exit 0
fi

binary="$here/target/release/ablecraft"
if [ ! -x "$binary" ]; then
    echo "No built AbleCraft at $binary - build it first: cargo build --release --offline" >&2
    exit 1
fi

# the program
mkdir -p "$bin_dir"
cp "$binary" "$bin_dir/ablecraft"

# the icon in every size (the desktop picks the one it needs)
for size_dir in "$here"/assets/icon/hicolor/*; do
    size="$(basename "$size_dir")"
    mkdir -p "$icons_dir/$size/apps"
    cp "$size_dir/apps/ablecraft.png" "$icons_dir/$size/apps/ablecraft.png"
done

# the menu entry, pointing at the installed program (works even when ~/.local/bin isn't on PATH)
mkdir -p "$apps_dir"
sed "s|^Exec=ablecraft|Exec=$bin_dir/ablecraft|" "$here/assets/linux/ablecraft.desktop" > "$apps_dir/ablecraft.desktop"
chmod 644 "$apps_dir/ablecraft.desktop"

refresh
echo "AbleCraft is in the app menu with its icon (program: $bin_dir/ablecraft)."
