#!/bin/sh
# Makes dist/AbleCraft-<version>-windows-x64.exe on Windows (Git Bash): the release program,
# one file with its icon built in, nothing else needed (the manual, sounds and demo are inside).
#   sh tools/package-windows.sh
set -e
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release --offline --locked
mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}/release/ablecraft.exe" "dist/AbleCraft-$VERSION-windows-x64.exe"
echo "made dist/AbleCraft-$VERSION-windows-x64.exe"
