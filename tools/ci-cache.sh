#!/bin/sh
# What GitHub's jobs keep from one run to the next: the build output of the crates in vendor/, and
# nothing of AbleCraft's own (.github/actions/vendor-cache runs these - #1306).
#   sh tools/ci-cache.sh key NAME   # prints the cache's name for this job
#   sh tools/ci-cache.sh settle     # before a build with a kept target/
#   sh tools/ci-cache.sh trim       # before target/ is kept: takes out all but the vendored output
# A kept build can't make a wrong one pass: a cache is only ever used whole, for the very same
# vendor/, Cargo.toml, Cargo.lock, .cargo/, this script, Rust and system image with its version (all
# in its name), and AbleCraft and its tests are compiled in every run.
set -e
unset CDPATH
cd "$(dirname "$0")/.."
case "$1" in
key)
    [ -n "$2" ] || { echo "the job's name is missing" >&2; exit 1; }
    # (Git's own sum of the folder: reading its 45,000 files again would take minutes. The commit is
    # what the job checked out)
    parts=$(git rev-parse HEAD:vendor HEAD:.cargo HEAD:Cargo.toml HEAD:Cargo.lock HEAD:tools/ci-cache.sh && rustc -vV)
    # (the image's version too: vendor/ holds C and C++ code, built with the compiler and system files
    # of the image, and a new image of the same name can have others - #1399)
    sum=$(printf '%s\n%s\n%s\n' "$parts" "$ImageOS" "$ImageVersion" | git hash-object --stdin)
    # (the sum last: GitHub also takes a cache whose name only begins with the one asked for)
    echo "vendor-$2-$sum"
    ;;
settle)
    # Cargo tells by a file's date whether a crate that isn't from crates.io changed, and a checkout
    # dates every file now. Their content is in the cache's name, so one old date is right for all
    find vendor -exec touch -t 202001010000 {} +
    ;;
trim)
    # (never a person's own build folder)
    [ -n "$GITHUB_ACTIONS" ] || { echo "only for GitHub's jobs: it empties most of target/" >&2; exit 1; }
    for d in target/* target/.[!.]*; do
        case "$d" in
        target/debug | target/release)
            for e in "$d"/* "$d"/.[!.]*; do
                case "$e" in
                */deps | */build | */.fingerprint) ;;
                *) rm -rf "$e" ;;
                esac
            done
            # (the package's programs, its tests, its build script and what Cargo knows of them. From
            # Cargo 1.100 on all of that lies in build/ablecraft)
            rm -rf "$d"/deps/*ablecraft* "$d"/build/ablecraft* "$d"/.fingerprint/ablecraft-*
            ;;
        target/.rustc_info.json) ;;
        *) rm -rf "$d" ;;
        esac
    done
    kept=$(du -sk target)
    echo "kept: $((${kept%%[!0-9]*} / 1024)) MB before packing"
    ;;
*)
    echo "key NAME, settle or trim?" >&2
    exit 1
    ;;
esac
