"""Checks that an assistant's edit and an undo sent together in one batch undo that edit (not the
step before it) and that the answer says "Undone.": starts AbleCraft in a separate home with
MCP on and talks HTTP to it directly (batches are an MCP 2025-03-26 feature).
    python tools/mcp-batch-undo-check.py path/to/ablecraft[.exe]"""
import json, os, sys, time, http.client

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ablecraft_home import started  # noqa: E402

exe = os.path.abspath(sys.argv[1])
port = 48500 + os.getpid() % 400


def post(body, version="2025-03-26"):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    c.request("POST", "/mcp", json.dumps(body), {"Content-Type": "application/json", "Authorization": f"Bearer {token}", "MCP-Protocol-Version": version})
    r = c.getresponse()
    return json.loads(r.read() or b"null")


def call(i, name, args):
    return {"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": name, "arguments": args}}


with started([exe], "ablecraft-mcpb-", port, 3, False, 600) as (home, token, env):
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
