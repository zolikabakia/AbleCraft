"""Pictures of AbleCraft's popups in a theme, through the control channel (a window opens for a
few seconds). Each step clicks somewhere, takes a picture, then presses Escape.
    python tools/capture-popups.py path/to/ablecraft[.exe] "Theme name" OUTDIR [x,y,button ...]
A step is one of:
  "x,y" (left click, then Escape), "x,y,right", "keep:x,y" (a click that leaves the popup open),
  "dbl:x,y" (a double-click), "move:x,y" (the pointer rests there),
  "drag:x1,y1,x2,y2[,middle|right][,alt|ctrl|shift]", "wheel:x,y,dx,dy[,ctrl][,shift][,alt]",
  "hold:KEY" / "release" (a key held down, let go), "cmd:<command id>".
With no steps only the window is pictured. A step it doesn't know stops the run.
Pictures are saved as OUTDIR/<n>.png."""
import base64, json, os, shutil, socket, subprocess, sys, tempfile, time

exe, theme, out = os.path.abspath(sys.argv[1]), sys.argv[2], os.path.abspath(sys.argv[3])
steps = sys.argv[4:]
os.makedirs(out, exist_ok=True)
home = tempfile.mkdtemp(prefix="ablecraft-popups-")
token = os.urandom(32).hex()
port = 47000 + os.getpid() % 900
env = dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_CONTROL_TOKEN=token, ABLECRAFT_THEME=theme, ABLECRAFT_MULTI="1")
if os.environ.get("CAPTURE_DEMO"):
    env["ABLECRAFT_DEMO"] = os.environ["CAPTURE_DEMO"]


def call(method, params=None):
    with socket.create_connection(("127.0.0.1", port), timeout=20) as s:
        f = s.makefile("rwb")
        f.write((json.dumps({"id": 0, "method": "auth", "params": {"token": token}}) + "\n").encode())
        f.write((json.dumps({"id": 1, "method": method, "params": params or {}}) + "\n").encode())
        f.flush()
        auth = json.loads(f.readline())
        if not auth.get("ok"):
            return auth
        return json.loads(f.readline())


def shot(name):
    r = call("ui.screenshot", {})
    res = r.get("result") or {}
    data = res.get("base64") or res.get("png") or res.get("data")
    if isinstance(data, str):
        with open(os.path.join(out, name), "wb") as fh:
            fh.write(base64.b64decode(data))
        print("saved", name)
    else:
        print("no picture:", str(r)[:300])


# CAPTURE_SET=path opens that Set first
args = [exe] + ([os.environ["CAPTURE_SET"]] if os.environ.get("CAPTURE_SET") else []) + ["--control", str(port)]
app = subprocess.Popen(args, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    for _ in range(60):
        try:
            if call("app.state").get("ok"):
                break
        except (OSError, ValueError):
            pass
        time.sleep(0.5)
    else:
        sys.exit("FAIL: AbleCraft did not start")
    time.sleep(1.0)
    shot("0.png")
    for n, step in enumerate(steps, 1):
        if step.startswith("drag:"):
            # drag:x1,y1,x2,y2[,middle|right][,alt|ctrl|shift] - a drag (left button unless named;
            # a browser item onto a track, a middle-button pan, an Alt-drag copy ...)
            parts = step[5:].split(",")
            x1, y1, x2, y2 = (float(v) for v in parts[:4])
            req = {"from": {"x": x1, "y": y1}, "to": {"x": x2, "y": y2}, "steps": 12}
            for extra in parts[4:]:
                if extra in ("middle", "right"):
                    req["button"] = extra
                elif extra in ("alt", "ctrl", "shift"):
                    req[extra] = True
            print(step, call("ui.drag", req))
            time.sleep(1.0)
            shot(f"{n}.png")
            continue
        if step.startswith("hold:") or step == "release":
            # hold:KEY - a key held down (the computer keyboard plays notes); release lets go
            r = call("ui.key", {"key": step[5:], "hold": True}) if step != "release" else call("ui.release", {})
            print(step, r.get("ok"), str(r.get("error") or "")[:200])
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("wheel:"):
            # wheel:x,y,dx,dy[,ctrl][,shift][,alt] - wheel notches over a point, with keys held
            parts = step[6:].split(",")
            req = {"x": float(parts[0]), "y": float(parts[1]), "dx": float(parts[2]), "dy": float(parts[3]), "unit": "lines"}
            for extra in parts[4:]:
                if extra not in ("ctrl", "shift", "alt"):
                    sys.exit(f"FAIL: {step}: a wheel step takes ctrl, shift or alt, not {extra!r}")
                req[extra] = True
            print(step, call("ui.wheel", req).get("ok"))
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("move:"):
            # move:x,y - the pointer rests there (the Info View and status line describe it)
            x, y = (float(v) for v in step[5:].split(","))
            print(step, call("ui.move", {"x": x, "y": y}).get("ok"))
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("cmd:"):
            # a catalogued command (a tool window, a dialog), pictured as it opens
            print(step, call("app.command", {"id": step[4:]}).get("ok"))
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("dbl:"):
            # dbl:x,y - a double-click that leaves things as they are
            x, y = (float(v) for v in step[4:].split(","))
            print(step, call("ui.click", {"x": x, "y": y, "count": 2}).get("ok"))
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        keep = step.startswith("keep:")
        if keep:
            step = step[5:]
        parts = step.split(",")
        params = {"x": float(parts[0]), "y": float(parts[1])}
        if len(parts) > 2:
            params["button"] = parts[2]
        print(step, call("ui.click", params).get("ok"))
        time.sleep(0.6)
        shot(f"{n}.png")
        if keep:
            continue
        call("ui.key", {"key": "Escape"})
        time.sleep(0.3)
finally:
    try:
        call("app.command", {"id": "file.quit"})
        app.wait(timeout=10)
    except Exception:
        app.kill()
    # (the separate AbleCraft home made for this check goes with it - #112)
    try:
        app.wait(timeout=10)
    except Exception:
        pass
    shutil.rmtree(home, ignore_errors=True)
