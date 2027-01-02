"""Pictures of AbleCraft's popups in a theme, through the control channel (a window opens for a
few seconds). Each step clicks somewhere, takes a picture, then presses Escape.
    python tools/capture-popups.py path/to/ablecraft[.exe] "Theme name" OUTDIR [x,y,button ...]
A step is one of:
  "x,y" (left click, then Escape), "x,y,right", "keep:x,y" (a click that leaves the popup open),
  "dbl:x,y" (a double-click), "move:x,y" (the pointer rests there),
  "drag:x1,y1,x2,y2[,middle|right][,alt|ctrl|shift]", "wheel:x,y,dx,dy[,ctrl][,shift][,alt]",
  "hold:KEY" / "release" (a key held down, let go), "cmd:<command id>".
With no steps only the window is pictured. A step it doesn't know stops the run.
Pictures are saved as OUTDIR/<n>.png. Exit status 1 when a step or a picture failed."""
import base64, os, shutil, subprocess, sys, tempfile, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import control_channel  # noqa: E402

exe, theme, out = os.path.abspath(sys.argv[1]), sys.argv[2], os.path.abspath(sys.argv[3])
steps = sys.argv[4:]
os.makedirs(out, exist_ok=True)
home = tempfile.mkdtemp(prefix="ablecraft-popups-")
token = os.urandom(32).hex()
port = control_channel.free_ports(1)[0]
env = dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_CONTROL_TOKEN=token, ABLECRAFT_THEME=theme, ABLECRAFT_MULTI="1")
# (what went wrong on the way: it was only printed, and the run ended well - #1670)
failures = []
if os.environ.get("CAPTURE_DEMO"):
    env["ABLECRAFT_DEMO"] = os.environ["CAPTURE_DEMO"]


def call(method, params=None):
    return control_channel.call(port, token, method, params, timeout=20)


def did(step, method, params):
    """One step's call: said, and a failure when it wasn't carried out."""
    r = call(method, params)
    print(step, r.get("ok"), str(r.get("error") or "")[:200])
    if not r.get("ok"):
        failures.append(step)


def held(step, extras, known):
    """The words after a step's numbers, each one of `known`: an unknown one (a typo) stops the run."""
    for extra in extras:
        if extra not in known:
            sys.exit(f"FAIL: {step}: a {step.split(':')[0] if ':' in step else 'click'} step takes {', '.join(known)}, not {extra!r}")
    return extras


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
        failures.append(f"no picture {name}")


# CAPTURE_SET=path opens that Set first
# (a .py stands in for AbleCraft in tools/mcp-check-test.py: run by this Python)
args = ([sys.executable, exe] if exe.endswith(".py") else [exe]) + ([os.environ["CAPTURE_SET"]] if os.environ.get("CAPTURE_SET") else []) + ["--control", str(port)]
app = None
try:
    app = subprocess.Popen(args, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if not (control_channel.wait_started(port, token, timeout=20) or {}).get("ok"):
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
            for extra in held(step, parts[4:], ("middle", "right", "alt", "ctrl", "shift")):
                if extra in ("middle", "right"):
                    req["button"] = extra
                else:
                    req[extra] = True
            did(step, "ui.drag", req)
            time.sleep(1.0)
            shot(f"{n}.png")
            continue
        if step.startswith("hold:") or step == "release":
            # hold:KEY - a key held down (the computer keyboard plays notes); release lets go
            did(step, *(("ui.key", {"key": step[5:], "hold": True}) if step != "release" else ("ui.release", {})))
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("wheel:"):
            # wheel:x,y,dx,dy[,ctrl][,shift][,alt] - wheel notches over a point, with keys held
            parts = step[6:].split(",")
            req = {"x": float(parts[0]), "y": float(parts[1]), "dx": float(parts[2]), "dy": float(parts[3]), "unit": "lines"}
            for extra in held(step, parts[4:], ("ctrl", "shift", "alt")):
                req[extra] = True
            did(step, "ui.wheel", req)
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("move:"):
            # move:x,y - the pointer rests there (the Info View and status line describe it)
            x, y = (float(v) for v in step[5:].split(","))
            did(step, "ui.move", {"x": x, "y": y})
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("cmd:"):
            # a catalogued command (a tool window, a dialog), pictured as it opens
            did(step, "app.command", {"id": step[4:]})
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        if step.startswith("dbl:"):
            # dbl:x,y - a double-click that leaves things as they are
            x, y = (float(v) for v in step[4:].split(","))
            did(step, "ui.click", {"x": x, "y": y, "count": 2})
            time.sleep(0.8)
            shot(f"{n}.png")
            continue
        keep = step.startswith("keep:")
        if keep:
            step = step[5:]
        parts = step.split(",")
        params = {"x": float(parts[0]), "y": float(parts[1])}
        # (one button: a second word was passed over, and a Ctrl meant to be held made a plain click whose
        # picture was taken for the other - #1863)
        if len(held(step, parts[2:], ("left", "right", "middle"))) > 1:
            sys.exit(f"FAIL: {step}: a click step takes one button")
        if len(parts) > 2:
            params["button"] = parts[2]
        did(step, "ui.click", params)
        time.sleep(0.6)
        shot(f"{n}.png")
        if keep:
            continue
        # (one not carried out leaves the popup over what the next steps click - #1864)
        did(f"{step} (Escape)", "ui.key", {"key": "Escape"})
        time.sleep(0.3)
finally:
    if app is not None:
        try:
            call("app.command", {"id": "file.quit"})
            app.wait(timeout=10)
        except Exception:
            app.kill()
        try:
            app.wait(timeout=10)
        except Exception:
            pass
    # (the separate AbleCraft home made for this check goes with it - #112 - also when AbleCraft never
    # started - #1865)
    shutil.rmtree(home, ignore_errors=True)
if failures:
    sys.exit("FAIL: " + "; ".join(failures))
