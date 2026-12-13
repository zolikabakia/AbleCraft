#!/bin/sh
# Prints AbleCraft's version: major.minor from Cargo.toml, then the number of commits in the
# history (git rev-list --count HEAD) - so every new commit on main is a higher version, with
# nobody editing a number (it sat at 0.3.0 for weeks). build.rs uses the same rule for the
# version the program shows; ABLECRAFT_VERSION set in the environment wins for both.
# Without git, or in a shallow clone (whose count would be wrong), the version in Cargo.toml.
# Run from the project folder: sh tools/version.sh
set -eu
if [ -n "${ABLECRAFT_VERSION:-}" ]; then
    echo "$ABLECRAFT_VERSION"
    exit 0
fi
BASE=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -1)
[ -n "$BASE" ] || { echo "no version found in Cargo.toml" >&2; exit 1; }
COUNT=""
if git rev-parse --is-inside-work-tree >/dev/null 2>&1 && [ "$(git rev-parse --is-shallow-repository 2>/dev/null)" = "false" ]; then
    COUNT=$(git rev-list --count HEAD 2>/dev/null || true)
fi
if [ -n "$COUNT" ]; then
    MAJOR_MINOR=$(echo "$BASE" | cut -d. -f1-2)
    echo "$MAJOR_MINOR.$COUNT"
else
    echo "no full git history: the version stays $BASE" >&2
    echo "$BASE"
fi
