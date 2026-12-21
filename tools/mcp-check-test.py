"""Tests tools/mcp-check.py itself, without AbleCraft: runs it against a stand-in for AbleCraft (this
file, with MCP_FAKE_MODE set) that behaves as asked, and checks the verdict.
    python tools/mcp-check-test.py
- "right": everything as AbleCraft does it - the check must PASS;
- "carries_out": the save outside the MCP folder and file.quit are carried out instead of
  refused - the check must FAIL and name them (#792);
- "never_answers": the second assistant's wait_for_change is never answered - the check must
  still end, and FAIL (#560: a live run can't make that case).
Exit status 0 when every case gives the verdict it must."""
import json, os, subprocess, sys, time

MODE = os.environ.get("MCP_FAKE_MODE")


def fake_app():
    """AbleCraft itself: its MCP server's port open (from config.toml in its home), until killed."""
    import socket
    home = os.environ["ABLECRAFT_HOME"]
    port = None
    with open(os.path.join(home, "config.toml")) as f:
        for line in f:
            if line.startswith("mcp_port"):
                port = int(line.split("=")[1])
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", port))
    s.listen(8)
    while True:
        try:
            c, _ = s.accept()
            c.close()
        except OSError:
            time.sleep(0.1)


def answer(i, result):
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": i, "result": result}) + "\n")
    sys.stdout.flush()


def text(t, error=False, structured=None):
    r = {"content": [{"type": "text", "text": t}]}
    if error:
        r["isError"] = True
    if structured is not None:
        r["structuredContent"] = structured
    return r


def fake_bridge(waiter):
    """`ablecraft --mcp-stdio` / `--mcp`: answers each request on stdin."""
    home = os.environ["ABLECRAFT_HOME"]
    for line in sys.stdin:
        msg = json.loads(line)
        i, m, p = msg.get("id"), msg.get("method"), msg.get("params") or {}
        if i is None:
            continue
        if m == "initialize":
            answer(i, {"protocolVersion": "2025-06-18", "serverInfo": {"name": "fake", "version": "0"}, "capabilities": {}})
        elif m == "tools/list":
            answer(i, {"tools": [{"name": "set_info"}]})
        elif m == "tools/call":
            name, args = p.get("name"), p.get("arguments") or {}
            if name == "wait_for_change":
                if MODE == "never_answers":
                    time.sleep(3600)
                time.sleep(0.5)
                answer(i, text("Playback started", structured={"what": "playing", "changed": True}))
            elif name == "save_set":
                f = args.get("file", "")
                if ".." in f and MODE != "carries_out":
                    answer(i, text("Refused: outside the MCP folder", error=True))
                    continue
                os.makedirs(os.path.join(home, "MCP"), exist_ok=True)
                with open(os.path.normpath(os.path.join(home, "MCP", f + ".ablecraft")), "w") as out:
                    out.write("{}")
                answer(i, text("Saved"))
            elif name == "run_command" and args.get("id") in ("file.quit", "options.settings"):
                if MODE == "carries_out" and args.get("id") == "file.quit":
                    answer(i, text("Done"))
                else:
                    answer(i, text("Refused: that needs the person", error=True))
            elif name == "save_project":
                answer(i, text("The Set has no file yet", error=True))
            elif name == "list_commands":
                answer(i, text("commands", structured={"commands": []}))
            else:
                answer(i, text("ok"))
        else:
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": i, "error": {"code": -32601, "message": "no such method"}}) + "\n")
            sys.stdout.flush()


if MODE:
    if "--mcp-stdio" in sys.argv:
        fake_bridge(False)
    elif "--mcp" in sys.argv:
        fake_bridge(True)
    else:
        fake_app()
    sys.exit(0)

check = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mcp-check.py")
me = os.path.abspath(__file__)
cases = [("right", 0, ["PASS"]), ("carries_out", 1, ["FAIL", "file.quit", "save_set ../escape"]), ("never_answers", 1, ["FAIL", "wait_for_change"])]
bad = []
for mode, status, words in cases:
    t0 = time.time()
    try:
        r = subprocess.run([sys.executable, check, me], env=dict(os.environ, MCP_FAKE_MODE=mode), capture_output=True, text=True, timeout=150)
    except subprocess.TimeoutExpired:
        bad.append(f"{mode}: the check never ended (150 s)")
        continue
    last = (r.stdout.strip().splitlines() or [""])[-1]
    print(f"{mode}: exit {r.returncode} after {time.time() - t0:.0f} s: {last}")
    if r.returncode != status or not all(w in last for w in words):
        bad.append(f"{mode}: exit {r.returncode}, '{last}' (expected exit {status} naming {words})")
print("FAIL: " + "; ".join(bad) if bad else "PASS")
sys.exit(1 if bad else 0)
