"""Tests tools/mcp-check.py itself, and its neighbours mcp-batch-undo-check.py and
capture-popups.py, without AbleCraft: runs each against a stand-in for AbleCraft (this file, with
MCP_FAKE_MODE set) that behaves as asked, and checks the verdict.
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
  check must FAIL (#993);
- "stays_open": the bridge goes on after its input ends, "dies": it ends between two calls - the
  check must name that and what had failed before (#1667);
- "no_init": `initialize` is refused - the check must FAIL (#1668);
- a level after the program is refused (#1666);
- "undo_...": the batch's undo answers as it must, with other words, or not at all (#1669);
- "popups...": every step carried out, a click refused, no picture, a misspelt word (#1670), a click with
  a word too many or misspelt (#1863), and an Escape that isn't carried out (#1864);
- "letters": answers in letters the system's own code page hasn't got (#1862);
- a program that isn't there: every script ends, and none leaves its home behind (#1865) - nor does any
  other case;
- each case starts AbleCraft on the ports it was handed, which no other case has (#1870).
Exit status 0 when every case gives the verdict it must."""
import concurrent.futures, json, os, subprocess, sys, tempfile, time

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
            reply = {"id": 1, "ok": True, "result": None}
            if req.get("method") == "ui.screenshot" and MODE != "popups_no_picture":
                reply["result"] = {"base64": "cG5n"}
            if req.get("method") == ("ui.key" if MODE == "popups_no_escape" else "ui.click") and MODE in ("popups_refused", "popups_no_escape"):
                reply = {"id": 1, "ok": False, "error": "nothing there"}
            f.write(json.dumps(reply).encode() + b"\n")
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


def fake_http(port):
    """AbleCraft's MCP over HTTP, as far as mcp-batch-undo-check.py goes."""
    import http.server

    class One(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            words = {3: "Tempo 140", 4: "Undid something" if MODE == "undo_other_words" else "Undone.", 5: '{"tempo": 100}'}
            one = lambda m: {"jsonrpc": "2.0", "id": m["id"], "result": text(words.get(m["id"], "ok"))}
            out = [one(m) for m in body if not (m["id"] == 4 and MODE == "undo_left_out")] if isinstance(body, list) else one(body)
            data = json.dumps(out).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args):
            pass

    http.server.ThreadingHTTPServer(("127.0.0.1", port), One).serve_forever()


def note_port(port):
    """Notes that AbleCraft was started with `port`, for the check that no two cases share one."""
    with open(os.environ["MCP_FAKE_PORTS"], "a") as f:
        f.write(f"{port}\n")


def fake_app():
    """AbleCraft itself: its MCP server's port open (from config.toml in its home) and its control
    channel, until killed."""
    import socket
    home = os.environ["ABLECRAFT_HOME"]
    if "--control" in sys.argv:
        control = int(sys.argv[sys.argv.index("--control") + 1])
        note_port(control)
        fake_control(control, home)
    # (pictures ask for no MCP; the one waiting is ended by the check)
    while MODE.startswith("popups"):
        time.sleep(60)
    port = None
    with open(os.path.join(home, "config.toml")) as f:
        for line in f:
            if line.startswith("mcp_port"):
                port = int(line.split("=")[1])
    note_port(port)
    if MODE.startswith("undo"):
        fake_http(port)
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
    # (as UTF-8 whatever the system's own letters are, as AbleCraft does)
    sys.stdout.buffer.write(json.dumps({"jsonrpc": "2.0", "id": i, "result": result}, ensure_ascii=False).encode("utf-8") + b"\n")
    sys.stdout.buffer.flush()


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
        if m == "initialize" and MODE == "no_init":
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": i, "error": {"code": -32602, "message": "another protocol"}}) + "\n")
            sys.stdout.flush()
        elif m == "initialize":
            answer(i, {"protocolVersion": "2025-06-18", "serverInfo": {"name": "fake", "version": "0"}, "capabilities": {}})
        elif m == "tools/list":
            answer(i, {"tools": [{"name": "set_info"}]})
        elif m == "tools/call":
            name, args = p.get("name"), p.get("arguments") or {}
            if name == "load_demo" and MODE == "stops_answering":
                time.sleep(3600)
            # (something wrong before the bridge dies, or stays: it must be named too)
            if name == "add_track" and MODE in ("dies", "stays_open"):
                answer(i, text("no such sound", error=True))
                continue
            if name == "load_demo" and MODE == "dies":
                return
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
                answer(i, text("C:/Zene/\u00c1rv\u00edzt\u0171r\u0151 \u2603.wav" if MODE == "letters" else "ok"))
        else:
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": i, "error": {"code": -32601, "message": "no such method"}}) + "\n")
            sys.stdout.flush()
    if MODE == "stays_open":
        time.sleep(3600)


if MODE:
    if "--mcp-stdio" in sys.argv:
        fake_bridge(False)
    elif "--mcp" in sys.argv:
        fake_bridge(True)
    else:
        fake_app()
    sys.exit(0)

tools = os.path.dirname(os.path.abspath(__file__))
me = os.path.abspath(__file__)
# (mode, exit status, words of the verdict, and for the neighbours the script and what it is given)
cases = [("right", 0, ["PASS"]), ("carries_out", 1, ["FAIL", "file.quit", "save_set ../escape"]), ("never_answers", 1, ["FAIL", "wait_for_change"]),
         ("stops_answering", 1, ["FAIL", "no answer to tools/call load_demo"]),
         ("woken_by_assistant", 1, ["FAIL", "another assistant"]), ("never_wakes", 1, ["FAIL", "the person's playback"]),
         ("stays_open", 1, ["FAIL", "add_track", "the bridge didn't end"]), ("dies", 1, ["FAIL", "the bridge closed", "load_demo", "add_track"]),
         ("no_init", 1, ["FAIL", "initialize"]), ("right", 1, ["usage"], "mcp-check.py", ["0"]),
         ("undo_right", 0, ["PASS"], "mcp-batch-undo-check.py", []), ("undo_other_words", 1, ["FAIL", "Undid something"], "mcp-batch-undo-check.py", []),
         ("undo_left_out", 1, ["FAIL", "not to 3 and 4"], "mcp-batch-undo-check.py", []),
         ("popups", 0, [], "capture-popups.py", ["Dark", "OUT", "10,10", "drag:1,1,2,2,ctrl", "wheel:1,1,0,1,shift", "move:1,1", "cmd:help.about", "dbl:1,1", "hold:A", "release"]),
         ("popups_refused", 1, ["FAIL", "10,10"], "capture-popups.py", ["Dark", "OUT", "10,10", "move:1,1"]),
         ("popups_no_picture", 1, ["FAIL", "no picture 0.png"], "capture-popups.py", ["Dark", "OUT"]),
         ("popups", 1, ["FAIL", "crtl"], "capture-popups.py", ["Dark", "OUT", "drag:1,1,2,2,crtl"]),
         ("popups", 1, ["FAIL", "ctrl"], "capture-popups.py", ["Dark", "OUT", "10,10,right,ctrl"]),
         ("popups", 1, ["FAIL", "one button"], "capture-popups.py", ["Dark", "OUT", "10,10,right,left"]),
         ("popups", 0, [], "capture-popups.py", ["Dark", "OUT", "10,10,right", "keep:10,10,middle"]),
         ("popups_no_escape", 1, ["FAIL", "10,10 (Escape)"], "capture-popups.py", ["Dark", "OUT", "10,10"]),
         ("letters", 0, ["PASS"]),
         ("gone", 1, [], "mcp-check.py", []), ("gone", 1, [], "mcp-batch-undo-check.py", []), ("gone", 1, [], "single-instance-check.py", []), ("gone", 1, [], "capture-popups.py", ["Dark", "OUT"])]


def verdict(case, handed, used):
    """Runs the check for one case, with the ports `handed` to it: what is wrong with its verdict, or
    nothing. The ports AbleCraft was started with go into `used`."""
    mode, status, words, script, args = case if len(case) == 5 else (*case, "mcp-check.py", [])
    t0 = time.time()
    # (the stand-in answers at once: 8 s is plenty; only "stops_answering" waits it out)
    env = dict(os.environ, MCP_FAKE_MODE=mode, MCP_CHECK_WAIT="8", CHECK_PORTS=" ".join(map(str, handed)))
    try:
        with tempfile.TemporaryDirectory(prefix="ablecraft-check-test-") as out:
            # (each has a temp folder of its own, where a home left behind shows)
            noted = os.path.join(out, "ports")
            env.update(TMPDIR=out, TEMP=out, TMP=out, MCP_FAKE_PORTS=noted)
            program = os.path.join(out, "gone.exe") if mode == "gone" else me
            r = subprocess.run([sys.executable, os.path.join(tools, script), program] + [out if a == "OUT" else a for a in args], env=env, capture_output=True, text=True, errors="replace", timeout=150)
            if os.path.exists(noted):
                with open(noted) as f:
                    used.extend(int(p) for p in f.read().split())
            left = [f for f in os.listdir(out) if f.startswith("ablecraft-")]
            if left:
                return f"{mode} {script}: left {left} behind"
    except subprocess.TimeoutExpired:
        return f"{mode}: the check never ended (150 s)"
    # (the verdict: the check's last line, or the one it left with - sys.exit - on the error output)
    said = [x.strip().splitlines()[-1] for x in (r.stdout, r.stderr) if x.strip()]
    last = next((x for x in said if x.startswith(("PASS", "FAIL", "usage"))), "no verdict")
    print(f"{mode}: exit {r.returncode} after {time.time() - t0:.0f} s: {last}")
    if r.returncode != status or not all(w in last for w in words):
        return f"{mode}: exit {r.returncode}, '{last}' (expected exit {status} naming {words})"


# (side by side: each has a home and ports of its own, all picked here - #1870)
sys.path.insert(0, tools)
import control_channel  # noqa: E402

ports = control_channel.free_ports(200)
if len(set(ports)) != 200:
    sys.exit("FAIL: free_ports gave one port twice")
with concurrent.futures.ThreadPoolExecutor(8) as pool:
    handed = [ports[k::len(cases)] for k in range(len(cases))]
    used = [[] for _ in cases]
    bad = [b for b in pool.map(verdict, cases, handed, used) if b]
for case, own, got in zip(cases, handed, used):
    others = {p for u in used if u is not got for p in u}
    if not set(got) <= set(own) or others & set(got):
        bad.append(f"{case[0]}: started on the ports {got}, not on its own {own}")
# (every script that starts AbleCraft was seen to, with each port it asks for)
for script, n in (("mcp-check.py", 2), ("mcp-batch-undo-check.py", 1), ("capture-popups.py", 1)):
    if n not in [len(set(u)) for c, u in zip(cases, used) if (c[3] if len(c) == 5 else "mcp-check.py") == script]:
        bad.append(f"{script}: no case started AbleCraft on {n} ports")
print("FAIL: " + "; ".join(bad) if bad else "PASS")
sys.exit(1 if bad else 0)
