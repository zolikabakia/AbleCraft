"""Tests tools/mcp-check.py itself, without AbleCraft: runs it against a stand-in for AbleCraft (this
file, with MCP_FAKE_MODE set) that behaves as asked, and checks the verdict.
    python tools/mcp-check-test.py
- "right": everything as AbleCraft does it - the check must PASS;
- "carries_out": the save outside the MCP folder and file.quit are carried out instead of
  refused - the check must FAIL and name them (#792);
- "never_answers": the second assistant's wait_for_change is never answered - the check must
  still end, and FAIL (#560: a live run can't make that case);
- "stops_answering": AbleCraft never answers load_demo while the bridge stays open - the check must
  end, and FAIL naming it (#1194);
- "woken_by_assistant": another assistant's playback ends the wait (what #826 ruled out) - the
  check must FAIL (#993);
- "never_wakes": the person's playback, through the control channel, doesn't end the wait - the
  check must FAIL (#993).
Exit status 0 when every case gives the verdict it must."""
import concurrent.futures, json, os, subprocess, sys, time

MODE = os.environ.get("MCP_FAKE_MODE")


def fake_control(port, home):
    """AbleCraft's control channel (`--control PORT`): `auth`, then one request a connection; an
    app.command is the person's doing, noted for the waits (the file person_played)."""
    import socket, threading
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("127.0.0.1", port))
    s.listen(8)

    def one(c):
        with c:
            f = c.makefile("rwb")
            json.loads(f.readline())
            f.write(b'{"id": 0, "ok": true}\n')
            req = json.loads(f.readline())
            if req.get("method") == "app.command":
                open(os.path.join(home, "person_played"), "w").close()
            f.write(b'{"id": 1, "ok": true, "result": null}\n')
            f.flush()

    def serve():
        while True:
            c, _ = s.accept()
            threading.Thread(target=one, args=(c,), daemon=True).start()

    threading.Thread(target=serve, daemon=True).start()


def fake_wait(i, args, home):
    """wait_for_change as #826 has it: ended by the person's playback, not by another assistant's
    (unless MODE breaks one or the other); "nothing changed" when its time is up."""
    if MODE == "never_answers":
        time.sleep(3600)
    until = time.time() + float(args.get("seconds", 20))
    while time.time() < until:
        person = os.path.exists(os.path.join(home, "person_played")) and MODE != "never_wakes"
        other = os.path.exists(os.path.join(home, "assistant_played")) and MODE == "woken_by_assistant"
        if person or other:
            answer(i, text("Playback started.", structured={"what": "Playback started.", "changed": True}))
            return
        time.sleep(0.05)
    answer(i, text("Nothing changed while waiting.", structured={"what": "Nothing changed while waiting.", "changed": False}))


def fake_app():
    """AbleCraft itself: its MCP server's port open (from config.toml in its home) and its control
    channel, until killed."""
    import socket
    home = os.environ["ABLECRAFT_HOME"]
    if "--control" in sys.argv:
        fake_control(int(sys.argv[sys.argv.index("--control") + 1]), home)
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
            if name == "load_demo" and MODE == "stops_answering":
                time.sleep(3600)
            if name == "wait_for_change":
                fake_wait(i, args, home)
            elif name == "transport" and args.get("action") == "play":
                # (another assistant's playback, as the waits see it)
                open(os.path.join(home, "assistant_played"), "w").close()
                answer(i, text("Playing"))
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
cases = [("right", 0, ["PASS"]), ("carries_out", 1, ["FAIL", "file.quit", "save_set ../escape"]), ("never_answers", 1, ["FAIL", "wait_for_change"]),
         ("stops_answering", 1, ["FAIL", "no answer to tools/call load_demo"]),
         ("woken_by_assistant", 1, ["FAIL", "another assistant"]), ("never_wakes", 1, ["FAIL", "the person's playback"])]


def verdict(case):
    """Runs the check for one case: what is wrong with its verdict, or nothing."""
    mode, status, words = case
    t0 = time.time()
    # (the stand-in answers at once: 8 s is plenty; only "stops_answering" waits it out)
    env = dict(os.environ, MCP_FAKE_MODE=mode, MCP_CHECK_WAIT="8")
    try:
        r = subprocess.run([sys.executable, check, me], env=env, capture_output=True, text=True, timeout=150)
    except subprocess.TimeoutExpired:
        return f"{mode}: the check never ended (150 s)"
    # (the verdict: the check's last line, or the one it left with - sys.exit - on the error output)
    said = [x.strip().splitlines()[-1] for x in (r.stdout, r.stderr) if x.strip()]
    last = next((x for x in said if x.startswith(("PASS", "FAIL"))), "no verdict")
    print(f"{mode}: exit {r.returncode} after {time.time() - t0:.0f} s: {last}")
    if r.returncode != status or not all(w in last for w in words):
        return f"{mode}: exit {r.returncode}, '{last}' (expected exit {status} naming {words})"


# (side by side: each has a home and ports of its own, by its process id)
with concurrent.futures.ThreadPoolExecutor(3) as pool:
    bad = [b for b in pool.map(verdict, cases) if b]
print("FAIL: " + "; ".join(bad) if bad else "PASS")
sys.exit(1 if bad else 0)
