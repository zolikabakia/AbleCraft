"""Checks that an assistant's edit and an undo sent together in one batch undo that edit (not the
step before it) and that the answer says "Undone.": starts AbleCraft in a separate home with
MCP on and talks HTTP to it directly (batches are an MCP 2025-03-26 feature).
    python tools/mcp-batch-undo-check.py path/to/ablecraft[.exe]"""
import json, os, socket, subprocess, sys, tempfile, time, http.client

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
    time.sleep(1.0)
    post({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "b", "version": "1"}}})
    # a first kept step: tempo 100
    post(call(2, "set_tempo_key", {"tempo": 100}))
    time.sleep(0.5)
    # then, in one batch: tempo 140 and undo - the undo must take back the 140, not the 100
    out = post([call(3, "set_tempo_key", {"tempo": 140}), call(4, "undo", {})])
    for r in out:
        print(r["id"], (r.get("result") or {}).get("content", [{}])[0].get("text"), "error" if (r.get("result") or {}).get("isError") else "")
    info = post(call(5, "set_info", {}))
    tempo = json.loads(info["result"]["content"][0]["text"])["tempo"]
    print("tempo after the batch:", tempo, "(expected 100)")
finally:
    app.kill()
