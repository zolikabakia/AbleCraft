#!/bin/sh
# Runs AbleCraft's newer features on Linux (for example in WSL) after `build-linux.sh`, with a
# separate AbleCraft home so the real settings and autosaves stay untouched:
#   CARGO_TARGET_DIR=... sh tools/linux-feature-check.sh [path/to/ablecraft]
# It checks: the MCP server over a pipe (new Set, a track, a clip, export, save), the log file,
# the 3-minute demo render, every export format from the command line, the stress test, and
# that the window opens and draws (a --screenshot picture). Results go to a new temporary folder.
B=${1:-${CARGO_TARGET_DIR:-target}/release/ablecraft}
W=$(mktemp -d)
export ABLECRAFT_HOME="$W/home"
echo "== MCP over a pipe"
printf '%s\n' \
 '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}' \
 '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
 '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"new_set","arguments":{"tempo":110}}}' \
 '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"add_track","arguments":{"name":"Keys","sound":"Warm Tine Piano"}}}' \
 '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"add_clip","arguments":{"track":0,"bars":1,"bar":0,"length_bars":4,"notes":[{"pitch":57,"length":3},{"pitch":60,"length":3},{"pitch":64,"length":3}]}}}' \
 '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"export_audio","arguments":{"file":"linux.ogg"}}}' \
 '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"save_set","arguments":{"file":"linux"}}}' \
 | "$B" --mcp "$W/mcp" 2>"$W/mcp.err" > "$W/mcp.out"
echo "replies: $(wc -l < "$W/mcp.out") lines, every one JSON-RPC: $(grep -c '"jsonrpc":"2.0"' "$W/mcp.out")"
grep -o '"text":"[^"]*"' "$W/mcp.out" | cut -c1-150
ls -la "$W/mcp"
echo "== log file"
ls "$W/home/logs"
head -1 "$W/home/logs/ablecraft.log"
echo "== 3-minute demo render"
"$B" --make-demo3 "$W/demo" 2>/dev/null
ls -la "$W/demo"
echo "== export formats from the command line"
for e in wav aiff flac m4a ogg mp3; do "$B" --demo3 --export "$W/x.$e" 2>/dev/null | tail -1; done
echo "== stress"
"$B" --stress "$W/stress.md" >/dev/null 2>&1
grep -E "^\| (1|8|64) \||No problems|opened whole|\| giant Set" "$W/stress.md"
echo "== the window (a picture)"
timeout 120 "$B" --screenshot "$W/shot.png" 2>"$W/shot.err"
ls -la "$W/shot.png" 2>&1
tail -2 "$W/shot.err"
echo "results in $W"
