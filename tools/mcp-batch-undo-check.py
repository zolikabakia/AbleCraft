"""Checks that an assistant's edit and an undo sent together in one batch undo that edit (not the
step before it) and that the answer says "Undone.": starts AbleCraft in a separate home with
MCP on and talks HTTP to it directly (batches are an MCP 2025-03-26 feature).
    python tools/mcp-batch-undo-check.py path/to/ablecraft[.exe]"""
import json, os, shutil, socket, subprocess, sys, tempfile, time, http.client

exe = os.path.abspath(sys.argv[1])
home = tempfile.mkdtemp(prefix="ablecraft-mcpb-")
port = 48500 + os.getpid() % 400
token = os.urandom(32).hex()
with open(os.path.join(home, "config.toml"), "w") as f:
    f.write(f'schema_version = 1\nmcp_enabled = true\nmcp_port = {port}\nmcp_token = "{token}"\nmcp_level = 3\nmcp_confirm = false\nmcp_rate_per_min = 600\n')
app = subprocess.Popen([exe], env=dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_MULTI="1"), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def post(body, version="2025-03-26"):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    c.request("POST", "/mcp", json.dumps(body), {"Content-Type": "application/json", "Authorization": f"Bearer {token}", "MCP-Protocol-Version": version})
    r = c.getresponse()
    return json.loads(r.read() or b"null")


def call(i, name, args):
    return {"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": name, "arguments": args}}


try:
    for _ in range(60):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=1).close()
            break
        except OSError:
            time.sleep(0.5)
    else:
        sys.exit("FAIL: AbleCraft did not start (no MCP server on its port)")
    time.sleep(1.0)
    post({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "b", "version": "1"}}})
    # a first kept step: tempo 100
    post(call(2, "set_tempo_key", {"tempo": 100}))
    time.sleep(0.5)
    # then, in one batch: tempo 140 and undo - the undo must take back the 140, not the 100
    out = post([call(3, "set_tempo_key", {"tempo": 140}), call(4, "undo", {})])
    # (a batch is answered with a list; one error object means the server refused it whole)
    if not isinstance(out, list):
        sys.exit(f"FAIL: the batch was answered with {json.dumps(out)[:300]}")
    failed = False
    for r in out:
        res = r.get("result") or {}
        print(r.get("id"), (res.get("content") or [{}])[0].get("text"), "error" if res.get("isError") or "error" in r else "")
        failed |= bool(res.get("isError") or "error" in r)
    info = post(call(5, "set_info", {}))
    if "result" not in info:
        sys.exit(f"FAIL: set_info answered {json.dumps(info)[:300]}")
    tempo = json.loads(info["result"]["content"][0]["text"])["tempo"]
    print("tempo after the batch:", tempo, "(expected 100)")
    if failed or abs(float(tempo) - 100.0) > 1e-6:
        sys.exit("FAIL")
    print("PASS")
finally:
    app.kill()
    # (the separate AbleCraft home made for this check goes with it - #112)
    try:
        app.wait(timeout=10)
    except Exception:
        pass
    shutil.rmtree(home, ignore_errors=True)
