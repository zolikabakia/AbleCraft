"""Checks a Windows build of AbleCraft: the program is a window program (its PE header's
subsystem is Windows GUI, 2 - a console program, 3, makes Windows open a command window beside
it on every start from the Start menu or a Set - #800), and `--version` still prints.
    python tools/check-windows-exe.py path/to/ablecraft.exe
Exit status 0 when both hold."""
import os, struct, subprocess, sys

exe = os.path.abspath(sys.argv[1])
with open(exe, "rb") as f:
    head = f.read(4096)
if head[:2] != b"MZ":
    sys.exit(f"FAIL: {exe} isn't a Windows program")
pe = struct.unpack_from("<I", head, 0x3C)[0]
if head[pe:pe + 4] != b"PE\0\0":
    sys.exit(f"FAIL: {exe} has no PE header")
# (the optional header follows the 20-byte file header; its subsystem field is 68 bytes in, for
# 32- and 64-bit programs alike)
subsystem = struct.unpack_from("<H", head, pe + 4 + 20 + 68)[0]
names = {2: "Windows GUI", 3: "console"}
print(f"subsystem: {subsystem} ({names.get(subsystem, 'other')})")
bad = []
if subsystem != 2:
    bad.append(f"the program is a {names.get(subsystem, str(subsystem))} program: Windows opens a command window beside it")
out = subprocess.run([exe, "--version"], capture_output=True, text=True, timeout=60)
print("--version:", out.stdout.strip() or "(nothing)", f"(exit {out.returncode})")
if out.returncode != 0 or "AbleCraft" not in out.stdout:
    bad.append("--version printed nothing")
print("FAIL: " + "; ".join(bad) if bad else "PASS")
sys.exit(1 if bad else 0)
