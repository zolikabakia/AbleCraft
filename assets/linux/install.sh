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
# (set by the person for their own shell, it makes `cd` look elsewhere first and print where it
# went: folders were found twice over, or in another place - #1664)
unset CDPATH

here="$(cd "$(dirname "$0")" && pwd)"
# (the source folder keeps this script in assets/linux; the download keeps it at its top)
[ -f "$here/assets/linux/ablecraft.desktop" ] || here="$(cd "$here/../.." && pwd)"
# (an XDG folder has to be a whole path: one that isn't is passed over, as the standard says and the
# program does - it put the menu entry inside the download's folder - #1673)
case "$XDG_DATA_HOME" in /*) data_dir="$XDG_DATA_HOME" ;; *) data_dir="$HOME/.local/share" ;; esac
case "$XDG_CONFIG_HOME" in /*) config_dir="$XDG_CONFIG_HOME" ;; *) config_dir="$HOME/.config" ;; esac
apps_dir="$data_dir/applications"
icons_dir="$data_dir/icons/hicolor"
mime_dir="$data_dir/mime"
# where the last install went and which version it was
state="$config_dir/AbleCraft/install.conf"

refresh() {
    # (the icon cache only brought up to date when there is one: written fresh, GTK would trust
    # it over icons other apps copy in later without updating it - #566)
    if [ -f "$icons_dir/icon-theme.cache" ]; then
        command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$icons_dir" 2>/dev/null || true
    fi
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

# compares two versions in semver order: prints -1 (the first is older), 0 or 1. A build part
# (+...) doesn't count, and a pre-release (1.2.0-beta.1) is older than its release (#563).
cmp_versions() {
    a="${1%%+*}"
    b="${2%%+*}"
    ac="${a%%-*}"
    bc="${b%%-*}"
    if [ "$ac" != "$bc" ]; then
        first=$(printf '%s\n%s\n' "$ac" "$bc" | sort -V | head -1)
        if [ "$first" = "$ac" ]; then echo -1; else echo 1; fi
        return
    fi
    ap=""
    bp=""
    case "$a" in *-*) ap="${a#*-}" ;; esac
    case "$b" in *-*) bp="${b#*-}" ;; esac
    if [ "$ap" = "$bp" ]; then
        echo 0
    elif [ -z "$ap" ]; then
        echo 1
    elif [ -z "$bp" ]; then
        echo -1
    else
        first=$(printf '%s\n%s\n' "$ap" "$bp" | sort -V | head -1)
        if [ "$first" = "$ap" ]; then echo -1; else echo 1; fi
    fi
}

ask() {
    # (no terminal to answer from: yes, as a script running it means it)
    [ -t 0 ] || return 0
    printf '%s [y/N] ' "$1"
    read -r a
    case "$a" in y|Y|yes|Yes) return 0 ;; *) return 1 ;; esac
}

# (an option it doesn't know - a typo, --uninstall, -h, --dir=FOLDER - is refused, not taken
# for a plain install - #633 - and so is anything after what it knows: `--dir FOLDER --remove`
# installed - #1672)
unknown=""
case "$1" in
    "" | --remove) [ $# -le 1 ] || unknown="$2" ;;
    --dir) [ $# -le 2 ] || unknown="$3" ;;
    *) unknown="$1" ;;
esac
if [ -n "$unknown" ]; then
    echo "Unknown option: $unknown" >&2
    echo "Usage: sh install.sh [--dir FOLDER | --remove]" >&2
    exit 1
fi

if [ "$1" = "--remove" ]; then
    program="${old_dir:-$HOME/.local/bin}/ablecraft"
    # (and what a copy that stopped half way left beside it - #1869)
    rm -f "$program.new"
    # (an older install.sh put the program inside a folder of that name: only that file goes)
    if [ -d "$program" ]; then program="$program/ablecraft.new"; fi
    rm -f "$program" "$apps_dir/ablecraft.desktop" "$mime_dir/packages/ablecraft-mime.xml"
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
    # (its whole path; the folder itself is made once everything is checked and the person has said
    # yes: a No left it behind, empty - #1671)
    case "$2" in
        /*) bin_dir="$2" ;;
        *) bin_dir="$(pwd)/$2" ;;
    esac
    [ ! -d "$bin_dir" ] || bin_dir="$(cd "$bin_dir" && pwd)"
fi
# (the menu entry names the program in quotes, as the desktop-entry rules ask - a space in the
# folder's path broke it; the four characters those quotes can't hold plainly are refused
# rather than half-escaped - #557)
case "$bin_dir" in
    *'"'* | *'`'* | *'$'* | *'\'*)
        echo "The install folder's path can't hold \" \` \$ or \\ : choose another with --dir" >&2
        exit 1 ;;
esac

# (a folder named ablecraft there - the source, cloned - can't become the program: `mv` put it
# inside that folder and the menu entry started nothing - #1309)
if [ -d "$bin_dir/ablecraft" ]; then
    echo "$bin_dir/ablecraft is a folder, so the program can't be put there: choose another place with --dir" >&2
    exit 1
fi

# the program: the download's, or the source folder's build (in CARGO_TARGET_DIR when that is
# set, as the build scripts use it; a relative one from the source folder - #632)
target_dir="${CARGO_TARGET_DIR:-$here/target}"
case "$target_dir" in
    /*) ;;
    *) target_dir="$here/$target_dir" ;;
esac
binary="$here/ablecraft"
[ -x "$binary" ] || binary="$target_dir/release/ablecraft"
if [ ! -x "$binary" ]; then
    echo "No AbleCraft program next to this script, nor a build at $target_dir/release - build it first: cargo build --release --offline" >&2
    exit 1
fi
version=""
[ -f "$here/VERSION" ] && version=$(head -1 "$here/VERSION")
# (from the source folder, the program's own word: the folder may have moved on since it was
# built, and the version recorded was one it wasn't - #1193)
[ -n "$version" ] || version=$("$binary" --version 2>/dev/null | sed -n 's/^AbleCraft \([0-9][^ ]*\).*/\1/p' | head -1 || true)
# (else as the packages and the program count it - major.minor.<commits>: the
# base version in Cargo.toml called a newer build older than an installed package - #692)
if [ -z "$version" ] && [ -f "$here/tools/version.sh" ]; then
    version=$(cd "$here" && sh tools/version.sh 2>/dev/null || true)
fi
[ -n "$version" ] || version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$here/Cargo.toml" 2>/dev/null | head -1)

# an earlier install: said, and asked about
if [ -n "$old_version" ] && [ -n "$version" ]; then
    case "$(cmp_versions "$old_version" "$version")" in
        0) ask "AbleCraft $version is installed already ($old_dir). Install it again?" || exit 0 ;;
        -1) ask "Update AbleCraft $old_version to $version (in $bin_dir)? Your settings, library and Sets stay as they are." || exit 0 ;;
        *) ask "A newer AbleCraft ($old_version) is installed. Replace it with the older $version?" || exit 0 ;;
    esac
fi

mkdir -p "$bin_dir"
bin_dir="$(cd "$bin_dir" && pwd)"
# (a running copy keeps the old file open: it is replaced, not written over. One that stops half way -
# a full disk, Ctrl+C - takes its part of the file with it - #1869)
trap 'rm -f "$bin_dir/ablecraft.new"' EXIT
trap 'exit 1' HUP INT TERM
cp "$binary" "$bin_dir/ablecraft.new"
mv -f "$bin_dir/ablecraft.new" "$bin_dir/ablecraft"
trap - EXIT HUP INT TERM
# where it went and which version, for the next update: written down as soon as it is there, before
# anything else can fail. Written last, an install into a new folder that stopped at the icons was
# forgotten: the next update made a second copy, and --remove left this one (#1859)
mkdir -p "$(dirname "$state")"
printf 'dir=%s\nversion=%s\n' "$bin_dir" "$version" > "$state"
# (moved with --dir: the old copy goes once the new one is in, whether or not either version
# could be read - the next --remove only knows the new folder - #562; not when both name the same
# file, as a link to the folder or /home beside /var/home do: that removed the new copy - #689)
if [ -n "$old_dir" ] && [ "$old_dir" != "$bin_dir" ] && ! [ "$old_dir/ablecraft" -ef "$bin_dir/ablecraft" ]; then
    rm -f "$old_dir/ablecraft"
fi

# the icon in every size (the desktop picks the one it needs)
for size_dir in "$here"/assets/icon/hicolor/*; do
    size="$(basename "$size_dir")"
    mkdir -p "$icons_dir/$size/apps"
    cp "$size_dir/apps/ablecraft.png" "$icons_dir/$size/apps/ablecraft.png"
done

# the menu entry, pointing at the installed program (works even when the folder isn't on PATH)
mkdir -p "$apps_dir"
{
    grep -v '^Exec=' "$here/assets/linux/ablecraft.desktop"
    # (a % in the path written %%, as the desktop-entry rules ask: one alone starts a field
    # code, and the entry broke - #631)
    printf 'Exec="%s/ablecraft" %%f\n' "$(printf '%s' "$bin_dir" | sed 's/%/%%/g')"
} > "$apps_dir/ablecraft.desktop"
chmod 644 "$apps_dir/ablecraft.desktop"

# the .ablecraft file type, so double-clicking a Set opens it with AbleCraft (#433)
mkdir -p "$mime_dir/packages"
cp "$here/assets/linux/ablecraft-mime.xml" "$mime_dir/packages/ablecraft-mime.xml"

refresh
echo "AbleCraft ${version:+$version }is in the app menu with its icon (program: $bin_dir/ablecraft)."
