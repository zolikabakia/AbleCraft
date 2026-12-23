"""For the check scripts that drive AbleCraft through its control channel (`--control PORT`):
one request, and the wait for a copy just started (tools/capture-popups.py,
tools/single-instance-check.py - #960)."""
import json, socket, time


def call(port, token, method, params=None, timeout=10):
    """One request on a new connection, after the control channel's `auth {token}`: its answer, or
    the auth answer when the token was refused."""
    with socket.create_connection(("127.0.0.1", port), timeout=timeout) as s:
        f = s.makefile("rwb")
        f.write((json.dumps({"id": 0, "method": "auth", "params": {"token": token}}) + "\n").encode())
        f.write((json.dumps({"id": 1, "method": method, "params": params or {}}) + "\n").encode())
        f.flush()
        auth = json.loads(f.readline())
        if not auth.get("ok"):
            return auth
        return json.loads(f.readline())


def wait_started(port, token, timeout=10):
    """Asks app.state every half second, 60 times, until it answers ok: that answer; when it never
    does, the last answer (None when none came)."""
    state = None
    for _ in range(60):
        try:
            state = call(port, token, "app.state", timeout=timeout)
            if state.get("ok"):
                return state
        except (OSError, ValueError):
            pass
        time.sleep(0.5)
    return state
