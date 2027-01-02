"""Checks MCP in the running AbleCraft (Settings > MCP): starts AbleCraft in a separate home with MCP
on, then talks to it the way an assistant does, through `ablecraft --mcp-stdio`, and prints each
answer. Nothing of the person's own settings is touched. The person's own doings (playback
started as if by hand) go through AbleCraft's control channel.
    python tools/mcp-check.py path/to/ablecraft[.exe]
It checks full access without asking; what the lower levels refuse, and asking first, have tests in
src/."""
import json, os, queue, subprocess, sys, threading, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ablecraft_home import started  # noqa: E402
import control_channel  # noqa: E402

# (a level and a confirm could be given once: every call they rightly refused was a FAIL - #1666)
if len(sys.argv) != 2:
    sys.exit("usage: python tools/mcp-check.py path/to/ablecraft[.exe]")
exe = os.path.abspath(sys.argv[1])
# (a .py stands in for AbleCraft in tools/mcp-check-test.py: run by this Python)
run = [sys.executable, exe] if exe.endswith(".py") else [exe]
port, control_port = control_channel.free_ports(2)
control_token = os.urandom(32).hex()
with started(run, "ablecraft-mcp-", port, 3, False, 60, args=["--control", str(control_port)], env_extra={"ABLECRAFT_CONTROL_TOKEN": control_token}) as (home, token, env):
    failures = []
    # (UTF-8, as AbleCraft writes it: read as the system's own letters, one that isn't among them ended the
    # thread that reads, and the check said there was no answer - #1862)
    bridge = subprocess.Popen(run + ["--mcp-stdio"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
    n = 0
    # (the bridge's answers are read by a thread of their own: AbleCraft that stopped answering
    # kept the check waiting for good, with no verdict - #1194. An answer takes AbleCraft a
    # minute at most; MCP_CHECK_WAIT: tools/mcp-check-test.py waits less)
    answer_wait = float(os.environ.get("MCP_CHECK_WAIT", "90"))
    lines = queue.Queue()

    def read_answers():
        for line in bridge.stdout:
            lines.put(line)
        lines.put("")

    threading.Thread(target=read_answers, daemon=True).start()

    def give_up(why):
        """Ends the check here, with what had failed before."""
        bridge.kill()
        sys.exit("FAIL: " + ", ".join([why] + failures))

    def send(method, params=None, note=False):
        global n
        msg = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        if not note:
            n += 1
            msg["id"] = n
        # (a bridge that died ended the check in a traceback, without what had failed before - #1667)
        try:
            bridge.stdin.write(json.dumps(msg) + "\n")
            bridge.stdin.flush()
        except OSError:
            give_up(f"the bridge closed before {method} {(params or {}).get('name', '')}")
        if note:
            return None
        try:
            line = lines.get(timeout=answer_wait)
        except queue.Empty:
            give_up(f"no answer to {method} {(params or {}).get('name', '')} in {answer_wait:.0f} s")
        if not line:
            give_up(f"the bridge closed before answering {method} {(params or {}).get('name', '')}")
        try:
            return json.loads(line)
        except ValueError:
            give_up(f"{method} was answered with {line[:200]!r}")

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
    # (no assistant can connect without it, whatever else answers - #1668)
    if "result" not in init:
        give_up(f"initialize answered {json.dumps(init)[:300]}")
    print("initialize:", init["result"].get("serverInfo"), init["result"].get("protocolVersion"))
    send("notifications/initialized", note=True)
    tools = send("tools/list", {})
    if "result" not in tools:
        give_up(f"tools/list answered {json.dumps(tools)[:300]}")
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

    def wait_while(seconds, change):
        """A second assistant, through plain --mcp, waits up to `seconds` for the next change while
        `change()` is made (only once the wait has been asked for - #590): its answer and how long
        it took. (A daemon thread, and the second process ended after: a wait that never answers
        can't keep the check from finishing - and counts as a failure - #560.)"""
        waited, asked = {}, threading.Event()

        def waiter():
            other = subprocess.Popen(run + ["--mcp"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
            waited["other"] = other
            steps = [("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "w", "version": "1"}}), ("tools/call", {"name": "wait_for_change", "arguments": {"seconds": seconds}})]
            for i, (m, p) in enumerate(steps):
                other.stdin.write(json.dumps({"jsonrpc": "2.0", "id": i + 1, "method": m, "params": p}) + "\n")
                other.stdin.flush()
                t0 = time.time()
                if m == "tools/call":
                    asked.set()
                waited[m] = (json.loads(other.stdout.readline()), time.time() - t0)
            other.stdin.close()

        th = threading.Thread(target=waiter, daemon=True)
        th.start()
        if not asked.wait(20):
            return None, 0.0
        # (a moment for the request to reach AbleCraft through the second bridge)
        time.sleep(1.0)
        change()
        th.join(seconds + 10)
        if waited.get("other"):
            try:
                waited["other"].kill()
            except Exception:
                pass
        r, secs = waited.get("tools/call", ({}, 0.0))
        res = r.get("result") or {}
        if res.get("isError") or r.get("error") or "structuredContent" not in res:
            return None, secs
        return res["structuredContent"], secs

    def person_plays():
        """Playback started by the person (the control channel runs the command as a click would)."""
        try:
            print("the person plays:", control_channel.call(control_port, control_token, "app.command", {"id": "playback.play"}))
        except (OSError, ValueError) as e:
            print("the person plays: no answer from the control channel:", e)

    # (nothing playing first: the waits are to see playback starting, nothing else)
    tool("launch", {"action": "stop_all"})
    tool("transport", {"action": "stop"})
    time.sleep(0.5)
    # another assistant's playback doesn't end a wait (#826: an assistant's own doings never
    # wake one; edits by assistants never did - #497)
    seen, secs = wait_while(4, lambda: tool("transport", {"action": "play", "bar": 0}))
    print(f"wait_for_change while another assistant played, answered after {secs:.1f} s:", seen and seen.get("what"))
    if seen is None or seen.get("changed") is not False:
        failures.append("wait_for_change (woken by another assistant's playback, or no answer)")
    tool("transport", {"action": "stop"})
    time.sleep(0.5)
    # the person's playback does (an answer that nothing changed is a wait that missed it - #590)
    seen, secs = wait_while(20, person_plays)
    print(f"wait_for_change while the person played, answered after {secs:.1f} s:", seen and seen.get("what"))
    if seen is None or seen.get("changed") is not True or not seen.get("what"):
        failures.append("wait_for_change (the person's playback not seen)")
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
    try:
        bridge.stdin.close()
        bridge.wait(timeout=10)
    except OSError:
        pass
    except subprocess.TimeoutExpired:
        bridge.kill()
        failures.append("the bridge didn't end when its input did")
    saved = os.path.isfile(os.path.join(home, "MCP", "check.ablecraft"))
    print("saved file there:", saved)
    if not saved:
        failures.append("save_set (no file)")
    # (nothing written outside the MCP folder by the save that must be refused - #792)
    escaped = [p for p in (os.path.join(home, "escape.ablecraft"), os.path.join(home, "escape")) if os.path.exists(p)]
    if escaped:
        failures.append("save_set ../escape (a file was written outside the MCP folder)")
    print("FAIL: " + ", ".join(failures) if failures else "PASS")
sys.exit(1 if failures else 0)
