"""End-to-end check of "one AbleCraft at a time" (src/single.rs), with a separate AbleCraft home:
starts AbleCraft with its control channel, launches it a second time with a Set, and asks the
first copy (over the control channel) which Set it has open; then quits it.
    python tools/single-instance-check.py path/to/ablecraft[.exe]
A window opens for a few seconds."""
import json, os, shutil, socket, subprocess, sys, tempfile, time

exe = os.path.abspath(sys.argv[1])
home = tempfile.mkdtemp(prefix="ablecraft-single-")
token = os.urandom(32).hex()
port = 47000 + os.getpid() % 900
env = dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_CONTROL_TOKEN=token)
env.pop("ABLECRAFT_MULTI", None)


def state_of():
    """The first copy's app.state result, or None when it doesn't answer (it died, or the
    channel is shut): a FAIL later, never a traceback - #636."""
    try:
        return call("app.state").get("result")
    except (OSError, ValueError):
        return None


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


# (the copy under test runs with a separate home: its hand-over pipe is its own, never the one
# of the person's AbleCraft - src/single.rs names it after ABLECRAFT_HOME too)
first = subprocess.Popen([exe, "--control", str(port)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
ok = False
try:
    state = None
    for _ in range(60):
        try:
            state = call("app.state")
            if state.get("ok"):
                break
        except (OSError, ValueError):
            pass
        time.sleep(0.5)
    else:
        sys.exit(f"FAIL: AbleCraft did not start (last answer: {state})")
    print("first copy running:", state)
    demo = os.path.join(home, "demo")
    subprocess.run([exe, "--make-demo3", demo], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    song = os.path.join(demo, "AbleCraft 3-Minute Demo.ablecraft")
    t0 = time.time()
    # (a second copy that doesn't hand over stays open: FAIL after 30 s, not a TimeoutExpired
    # traceback - #636)
    try:
        second = subprocess.run([exe, song], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)
        code = second.returncode
    except subprocess.TimeoutExpired:
        code = None
        print("second launch didn't hand over: still open after 30 s (closed now)")
    except OSError as e:
        code = None
        print("second launch couldn't start:", e)
    else:
        print(f"second launch ended after {time.time() - t0:.1f} s with code {code}")
    opened = None
    for _ in range(40):
        # (a null result or an error answer is "not yet", never a traceback - #568; no answer at
        # all - the first copy gone - too - #636)
        opened = (state_of() or {}).get("set")
        if opened:
            break
        time.sleep(0.25)
    print("first copy now has open:", opened)
    print("state:", state_of())
    try:
        same = bool(opened) and os.path.samefile(opened, song)
    except OSError:
        # (a path that isn't there is a mismatch: FAIL, not a traceback)
        same = False
    ok = same and code == 0
    print("PASS" if ok else "FAIL")
finally:
    try:
        call("app.command", {"id": "file.quit"})
        first.wait(timeout=15)
    except Exception:
        first.kill()
    print("first copy closed with code", first.poll())
    # (the separate AbleCraft home made for this check goes with it - #112)
    try:
        first.wait(timeout=10)
    except Exception:
        pass
    shutil.rmtree(home, ignore_errors=True)
sys.exit(0 if ok else 1)
