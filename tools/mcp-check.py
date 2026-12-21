"""Checks MCP in the running AbleCraft (Settings > MCP): starts AbleCraft in a separate home with MCP
on, then talks to it the way an assistant does, through `ablecraft --mcp-stdio`, and prints each
answer. Nothing of the person's own settings is touched.
    python tools/mcp-check.py path/to/ablecraft[.exe] [level 0-3] [confirm 0/1]"""
import json, os, shutil, socket, subprocess, sys, tempfile, time

exe = os.path.abspath(sys.argv[1])
# (a .py stands in for AbleCraft in tools/mcp-check-test.py: run by this Python)
run = [sys.executable, exe] if exe.endswith(".py") else [exe]
level = int(sys.argv[2]) if len(sys.argv) > 2 else 3
confirm = (sys.argv[3] == "1") if len(sys.argv) > 3 else False
home = tempfile.mkdtemp(prefix="ablecraft-mcp-")
port = 48000 + os.getpid() % 900
token = os.urandom(32).hex()
with open(os.path.join(home, "config.toml"), "w") as f:
    f.write(f'schema_version = 1\nmcp_enabled = true\nmcp_port = {port}\nmcp_token = "{token}"\nmcp_level = {level}\nmcp_confirm = {"true" if confirm else "false"}\nmcp_rate_per_min = 60\n')
env = dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_MULTI="1")
app = subprocess.Popen(run, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(60):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=1).close()
            break
        except OSError:
            time.sleep(0.5)
    else:
        sys.exit("FAIL: AbleCraft did not start (no MCP server on its port)")
    failures = []
    bridge = subprocess.Popen(run + ["--mcp-stdio"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    n = 0

    def send(method, params=None, note=False):
        global n
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not note:
            n += 1
            msg["id"] = n
        bridge.stdin.write(json.dumps(msg) + "\n")
        bridge.stdin.flush()
        if note:
            return None
        line = bridge.stdout.readline()
        if not line:
            sys.exit(f"FAIL: the bridge closed before answering {method}")
        try:
            return json.loads(line)
        except ValueError:
            sys.exit(f"FAIL: {method} was answered with {line[:200]!r}")

    # (calls that must be refused: saving outside the MCP folder, quitting, the settings - one
    # carried out is a failure: the path and permission guards have no other end-to-end check,
    # and their errors alone passed whether refused or done - #792)
    refused = {("save_set", "../escape"), ("run_command", "file.quit"), ("run_command", "options.settings")}
    # (and one whose error is the right answer, though doing it would be no harm: the Set here
    # was never saved by the person, so save_project has no file to save to)
    may_fail = {("save_project", None)}

    def tool(name, args=None):
        r = send("tools/call", {"name": name, "arguments": args or {}})
        res = r.get("result") or {}
        text = (res.get("content") or [{}])[0].get("text", "") if res else json.dumps(r.get("error"))
        bad = bool(res.get("isError") or "error" in r)
        print(f"{name}: {'ERROR ' if bad else ''}{text[:300]}")
        key = (name, (args or {}).get("file") or (args or {}).get("id"))
        if key in refused:
            if not bad:
                failures.append(f"{name} {key[1]} (carried out: it must be refused)")
        elif bad and key not in may_fail:
            failures.append(name)
        return res

    init = send("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}})
    print("initialize:", init.get("result", {}).get("serverInfo"), init.get("result", {}).get("protocolVersion"))
    send("notifications/initialized", note=True)
    tools = send("tools/list", {})
    if "result" not in tools:
        sys.exit(f"FAIL: tools/list answered {json.dumps(tools)[:300]}")
    print("tools:", [t["name"] for t in tools["result"]["tools"]])
    tool("set_info")
    tool("set_tempo_key", {"tempo": 128, "key": "A", "scale": "minor"})
    tool("add_track", {"name": "Assistant Keys", "sound": "Sub Bass"})
    tool("transport", {"action": "play", "bar": 0})
    time.sleep(1.0)
    tool("transport", {"action": "stop"})
    tool("undo")
    tool("save_set", {"file": "check"})
    tool("save_set", {"file": "../escape"})
    info = tool("set_info")
    # live work: the demo, what plays, launching, a clip's notes, and waiting for a change
    tool("load_demo", {"which": "small"})
    tool("live_state")
    tool("launch", {"action": "scene", "scene": 0})
    time.sleep(1.5)
    tool("live_state")
    tool("set_clip_notes", {"track": 0, "scene": 0, "notes": [{"pitch": 36, "start": 0}, {"pitch": 38, "start": 1}], "mode": "add"})
    import threading
    waited = {}
    asked = threading.Event()

    def waiter():
        # a second assistant, through plain --mcp, waits for the next change
        other = subprocess.Popen(run + ["--mcp"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        waited["other"] = other
        steps = [("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "w", "version": "1"}}), ("tools/call", {"name": "wait_for_change", "arguments": {"seconds": 20}})]
        for i, (m, p) in enumerate(steps):
            other.stdin.write(json.dumps({"jsonrpc": "2.0", "id": i + 1, "method": m, "params": p}) + "\n")
            other.stdin.flush()
            t0 = time.time()
            if m == "tools/call":
                # (the change is made only now that the wait has been asked for - #590)
                asked.set()
            waited[m] = (json.loads(other.stdout.readline()), time.time() - t0)
        other.stdin.close()

    # (a daemon thread, and the second process ended after the wait: a wait_for_change that
    # never answers can't keep the check from finishing - and counts as a failure - #560)
    # (stopped first: the change the wait is to see is playback starting, made through the first
    # assistant - edits by assistants don't end a wait, which waits for the person's or the
    # Set's playing changes (#497), so a tempo set by an assistant was never seen - #590)
    tool("transport", {"action": "stop"})
    time.sleep(0.5)
    th = threading.Thread(target=waiter, daemon=True)
    th.start()
    if not asked.wait(20):
        failures.append("wait_for_change (the second assistant never asked)")
    # (a moment for the request to reach AbleCraft through the second bridge)
    time.sleep(1.0)
    tool("transport", {"action": "play", "bar": 0})
    th.join(30)
    if waited.get("other"):
        try:
            waited["other"].kill()
        except Exception:
            pass
    r, secs = waited.get("tools/call", ({}, 0))
    what = ((r.get("result") or {}).get("structuredContent") or {}).get("what")
    print(f"wait_for_change answered after {secs:.1f} s:", what)
    # (an answer that nothing changed is a wait that missed the change - #590)
    changed = ((r.get("result") or {}).get("structuredContent") or {}).get("changed")
    if not what or changed is not True or (r.get("result") or {}).get("isError") or r.get("error"):
        failures.append("wait_for_change (no answer or no change seen)")
    tool("launch", {"action": "stop_all"})
    # every action: list them, pick a clip, run one, and one that needs the person is refused
    cmds = tool("list_commands")
    print("actions offered:", len(((cmds.get("structuredContent") or {}).get("commands")) or []))
    tool("select", {"track": 0, "scene": 0})
    tool("run_command", {"id": "edit.duplicate"})
    tool("run_command", {"id": "view.toggle_main_view"})
    tool("run_command", {"id": "file.quit"})
    tool("run_command", {"id": "options.settings"})
    tool("save_project")
    bridge.stdin.close()
    bridge.wait(timeout=10)
    saved = os.path.isfile(os.path.join(home, "MCP", "check.ablecraft"))
    print("saved file there:", saved)
    if not saved:
        failures.append("save_set (no file)")
    # (nothing written outside the MCP folder by the save that must be refused - #792)
    escaped = [p for p in (os.path.join(home, "escape.ablecraft"), os.path.join(home, "escape")) if os.path.exists(p)]
    if escaped:
        failures.append("save_set ../escape (a file was written outside the MCP folder)")
    print("FAIL: " + ", ".join(failures) if failures else "PASS")
finally:
    app.kill()
    # (the separate AbleCraft home made for this check goes with it - #112)
    try:
        app.wait(timeout=10)
    except Exception:
        pass
    shutil.rmtree(home, ignore_errors=True)
sys.exit(1 if failures else 0)
