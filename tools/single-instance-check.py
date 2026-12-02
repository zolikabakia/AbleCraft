"""End-to-end check of "one AbleCraft at a time" (src/single.rs), with a separate AbleCraft home:
starts AbleCraft with its control channel, launches it a second time with a Set, and asks the
first copy (over the control channel) which Set it has open; then quits it.
    python tools/single-instance-check.py path/to/ablecraft[.exe]
A window opens for a few seconds."""
import json, os, socket, subprocess, sys, tempfile, time

exe = os.path.abspath(sys.argv[1])
home = tempfile.mkdtemp(prefix="ablecraft-single-")
token = os.urandom(32).hex()
port = 47000 + os.getpid() % 900
env = dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_CONTROL_TOKEN=token)
env.pop("ABLECRAFT_MULTI", None)


def call(method, params=None):
    """One request on a new connection, after the control channel's `auth {token}`."""
    with socket.create_connection(("127.0.0.1", port), timeout=10) as s:
        f = s.makefile("rwb")
        f.write((json.dumps({"id": 0, "method": "auth", "params": {"token": token}}) + "\n").encode())
        f.write((json.dumps({"id": 1, "method": method, "params": params or {}}) + "\n").encode())
        f.flush()
        auth = json.loads(f.readline())
        if not auth.get("ok"):
            return auth
        return json.loads(f.readline())


first = subprocess.Popen([exe, "--control", str(port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(60):
        try:
            state = call("app.state")
            break
        except OSError:
            time.sleep(0.5)
    print("first copy running:", state)
    demo = os.path.join(home, "demo")
    subprocess.run([exe, "--make-demo3", demo], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    song = os.path.join(demo, "AbleCraft 3-Minute Demo.ablecraft")
    t0 = time.time()
    second = subprocess.run([exe, song], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)
    print(f"second launch ended after {time.time() - t0:.1f} s with code {second.returncode}")
    opened = None
    for _ in range(40):
        opened = call("app.state").get("result", {}).get("set")
        if opened:
            break
        time.sleep(0.25)
    print("first copy now has open:", opened)
    print("state:", call("app.state").get("result"))
    print("PASS" if opened and os.path.samefile(opened, song) else "FAIL")
finally:
    try:
        call("app.command", {"id": "file.quit"})
        first.wait(timeout=15)
    except Exception:
        first.kill()
    print("first copy closed with code", first.poll())
