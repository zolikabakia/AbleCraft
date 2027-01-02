#!/bin/sh
# Runs AbleCraft's newer features on Linux (for example in WSL) after `build-linux.sh`, with a
# separate AbleCraft home so the real settings and autosaves stay untouched:
#   CARGO_TARGET_DIR=... sh tools/linux-feature-check.sh [path/to/ablecraft]
# It checks: the MCP server over a pipe (new Set, a track, a clip, export, save), the log file,
# the 3-minute demo render, every export format from the command line, the stress test, and
# that the window opens and draws (a --screenshot picture). Results go to a new temporary folder.
# (run from the repository's root wherever it is started, as build-linux.sh is: a path given
# is taken from the folder it was started in, the default one from the root)
unset CDPATH
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [ -n "$1" ]; then
    case "$1" in /*) B="$1" ;; *) B="$(pwd)/$1" ;; esac
else
    T=${CARGO_TARGET_DIR:-target}
    case "$T" in /*) ;; *) T="$ROOT/$T" ;; esac
    B="$T/release/ablecraft"
fi
cd "$ROOT" || exit 1
[ -x "$B" ] || { echo "no AbleCraft at $B: build it first (build-linux.sh)"; exit 1; }
W=$(mktemp -d)
export ABLECRAFT_HOME="$W/home"
# every check that fails is counted; the script ends with 1 when any did
FAILS=0
fail() { echo "FAIL: $1"; FAILS=$((FAILS + 1)); }
# (AbleCraft, ended when it takes longer than CHECK_LIMIT seconds: one that hung was waited for without
# end, or its end by the limit was taken for the refusal looked for - #1861)
LIMIT=${CHECK_LIMIT:-1200}
able() { timeout "$LIMIT" "$B" "$@"; }
echo "== MCP over a pipe"
printf '%s\n' \
 '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}' \
 '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
 '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"new_set","arguments":{"tempo":110}}}' \
 '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"add_track","arguments":{"name":"Keys","sound":"Warm Tine Piano"}}}' \
 '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"add_clip","arguments":{"track":0,"bars":1,"bar":0,"length_bars":4,"notes":[{"pitch":57,"length":3},{"pitch":60,"length":3},{"pitch":64,"length":3}]}}}' \
 '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"export_audio","arguments":{"file":"linux.ogg"}}}' \
 '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"save_set","arguments":{"file":"linux"}}}' \
 | able --mcp "$W/mcp" 2>"$W/mcp.err" > "$W/mcp.out" || fail "MCP: the server ended with $?"
lines=$(wc -l < "$W/mcp.out"); rpc=$(grep -c '"jsonrpc":"2.0"' "$W/mcp.out")
echo "replies: $lines lines, every one JSON-RPC: $rpc"
[ "$lines" -ge 6 ] && [ "$rpc" -eq "$lines" ] || fail "MCP: expected 6 JSON-RPC replies, got $rpc of $lines lines"
grep -q '"isError":true' "$W/mcp.out" && fail "MCP: a tool answered with an error"
# (a call refused before any tool ran it is a JSON-RPC reply too, and counted as a good one - #1665)
grep -q '"error":{' "$W/mcp.out" && fail "MCP: a call was refused"
grep -o '"text":"[^"]*"' "$W/mcp.out" | cut -c1-150
ls -la "$W/mcp"
[ -s "$W/mcp/linux.ogg" ] || fail "MCP: no linux.ogg exported"
[ -s "$W/mcp/linux.ablecraft" ] || fail "MCP: no linux.ablecraft saved"
echo "== log file"
ls "$W/home/logs"
head -1 "$W/home/logs/ablecraft.log" || fail "no log file"
echo "== 3-minute demo render"
able --make-demo3 "$W/demo" 2>/dev/null || fail "--make-demo3 ended with $?"
ls -la "$W/demo"
echo "== export formats from the command line"
for e in wav aiff flac m4a ogg mp3; do
    # (its output through a file: piped on, how it ended was lost, and a file begun and not finished
    # was enough - #1860)
    able --demo3 --export "$W/x.$e" > "$W/export.out" 2>"$W/export.err" || fail "export to .$e ended with $?: $(tail -1 "$W/export.err")"
    tail -1 "$W/export.out"
    [ -s "$W/x.$e" ] || fail "export to .$e: no file"
done
echo "== stress"
able --stress "$W/stress.md" >/dev/null 2>&1 || fail "--stress reported a problem (ended with $?)"
grep -E "^\| (1|8|64) \||No problems|opened whole|\| giant Set" "$W/stress.md"
echo "== the window (a picture)"
[ "$LIMIT" -le 120 ] || LIMIT=120
able --screenshot "$W/shot.png" 2>"$W/shot.err" || fail "the window's picture ended with $?"
ls -la "$W/shot.png" 2>&1
[ -s "$W/shot.png" ] || fail "no picture of the window"
tail -2 "$W/shot.err"
# (a picture it can't write is a failure, not a 0 without a picture - #1654 - and the one AbleCraft
# itself ends with, 1: a crash or a hang isn't it - #1861)
able --screenshot "$W/shot.jpg" 2>/dev/null
code=$?
[ "$code" -eq 1 ] || fail "a picture that couldn't be saved ended with $code, not 1"
echo "results in $W"
if [ "$FAILS" -gt 0 ]; then echo "$FAILS checks failed"; exit 1; fi
echo "all checks passed"
