#!/bin/sh
# CI (build.yml's release job): puts the builds in out/ on the Releases page as v<version>-<commit>,
# marked Latest while the commit is still the branch's newest. Safe to run again for a commit that
# has a release, finished or not. (Tested with a stand-in for gh: src/main.rs, `release_tests`.)
# Needs GH_TOKEN, GITHUB_REPOSITORY, GITHUB_REF_NAME and GITHUB_SHA.
set -eu
ls out/* >/dev/null 2>&1 || { echo "nothing was built"; exit 1; }
V=$(sh tools/version.sh)
S=$(printf %.7s "$GITHUB_SHA")
T="v$V-$S"
# (Latest only while this commit is still the branch's newest: re-running an older run made its
# older builds the Latest release - #634. Asked again when GitHub doesn't answer, and no release
# without an answer: a failed call was taken for "an older commit", and the newest build silently
# never became Latest - #1190)
try=1
until HEAD_SHA=$(gh api "repos/$GITHUB_REPOSITORY/commits/$GITHUB_REF_NAME" --jq .sha) && [ -n "$HEAD_SHA" ]; do
    if [ "$try" -ge 5 ]; then
        echo "::error::GitHub didn't say which commit is the newest of $GITHUB_REF_NAME: not released. Run this job again."
        exit 1
    fi
    sleep $((try * ${RETRY_WAIT:-10}))
    try=$((try + 1))
done
if [ "$HEAD_SHA" = "$GITHUB_SHA" ]; then LATEST=--latest; else LATEST=--latest=false; fi
if gh release view "$T" >/dev/null 2>&1; then
    # the same commit built again (run by hand), or a release interrupted halfway through its
    # upload: its files replace the earlier ones, its Latest mark follows the same rule as a new
    # release's (#930), and one that was left a draft, which no visitor sees, is published (#1186)
    gh release upload "$T" out/* --clobber
    gh release edit "$T" "$LATEST" --draft=false
else
    gh release create "$T" out/* --target "$GITHUB_SHA" "$LATEST" --title "AbleCraft $V ($S)" \
        --notes "Windows: the setup installs or updates an earlier install in place (the install folder can be chosen); the plain .exe runs on its own. macOS (Apple silicon and Intel): open the .dmg and drag AbleCraft onto Applications (Replace updates the earlier one). Linux: unpack the .tar.gz and run sh install.sh (updates an earlier install; --dir chooses the folder), or run the AppImage. The manual is the PDF. Builds of commit $S."
fi
