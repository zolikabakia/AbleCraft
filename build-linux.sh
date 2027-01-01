#!/bin/sh
# Builds AbleCraft on Linux from this folder alone (see BUILDING.md): the libraries come from
# vendor/crates, the versions from Cargo.lock, nothing from the internet.
set -e
unset CDPATH
cd "$(dirname "$0")"
if [ ! -d vendor/crates ]; then
    echo "vendor/crates is missing: see 'If vendor/crates seems to be missing' in BUILDING.md" >&2
    exit 1
fi
for tool in cargo cc pkg-config; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "$tool is missing: see the Linux section of BUILDING.md" >&2
        exit 1
    fi
done
# (the Script window's language, Luau, is C++: built with the system's C++ compiler)
# (the build runs `c++`, or what CXX names: a system with only g++ or clang++ passed this check
# and then failed in the build - #1192)
if [ -z "${CXX:-}" ] && ! command -v c++ >/dev/null 2>&1; then
    for tool in g++ clang++; do
        if command -v "$tool" >/dev/null 2>&1; then
            CXX="$tool"
            export CXX
            break
        fi
    done
fi
CXX_TOOL="${CXX:-c++}"
if ! command -v "$CXX_TOOL" >/dev/null 2>&1 && ! command -v "${CXX_TOOL%% *}" >/dev/null 2>&1; then
    echo "a C++ compiler is missing (Fedora: gcc-c++, Ubuntu: build-essential or g++): see the Linux section of BUILDING.md" >&2
    exit 1
fi
if ! pkg-config --exists alsa; then
    echo "the ALSA development files are missing (Fedora: alsa-lib-devel, Ubuntu: libasound2-dev)" >&2
    exit 1
fi
cargo build --release --offline --locked
# (CARGO_TARGET_DIR, when set, moves the output)
echo "built: ${CARGO_TARGET_DIR:-target}/release/ablecraft"
