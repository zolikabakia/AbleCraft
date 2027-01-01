"""Checks a Windows build of AbleCraft: the program is a window program (its PE header's
subsystem is Windows GUI, 2 - a console program, 3, makes Windows open a command window beside
it on every start from the Start menu or a Set - #800), and `--version` still prints. And the
console program beside it, ablecraft-cli.exe, is a console program (3) that PowerShell waits for:
through it `--version` prints and a failing command line ends with a non-zero exit code (#839:
the shells don't wait for a window program, so its exit code was lost).
And in a console, an error is shown there while only the output goes to a file, and is in the file
when it is the errors that do (#1662).
    python tools/check-windows-exe.py path/to/ablecraft.exe
Exit status 0 when all hold."""
import ctypes, os, struct, subprocess, sys, tempfile

if sys.argv[1] == "--in-a-console":
    # (this script again, in a console of its own: a wrong option through cmd, as it is typed)
    exe, to, log, out = sys.argv[2:6]
    subprocess.run(f'cmd /s /c ""{exe}" --no-such-option {to} "{log}""')
    k = ctypes.windll.kernel32
    k.CreateFileW.restype = ctypes.c_void_p
    screen = ctypes.c_void_p(k.CreateFileW("CONOUT$", 0xC0000000, 3, None, 3, 0, None))
    text, n = ctypes.create_unicode_buffer(4000), ctypes.c_ulong()
    k.ReadConsoleOutputCharacterW(screen, text, 3999, 0, ctypes.byref(n))
    with open(out, "w", encoding="utf-8") as f:
        f.write(text.value)
    sys.exit()

exe = os.path.abspath(sys.argv[1])
names = {2: "Windows GUI", 3: "console"}


def subsystem_of(path):
    with open(path, "rb") as f:
        head = f.read(4096)
    if head[:2] != b"MZ":
        sys.exit(f"FAIL: {path} isn't a Windows program")
    pe = struct.unpack_from("<I", head, 0x3C)[0]
    if head[pe:pe + 4] != b"PE\0\0":
        sys.exit(f"FAIL: {path} has no PE header")
    # (the optional header follows the 20-byte file header; its subsystem field is 68 bytes in,
    # for 32- and 64-bit programs alike)
    return struct.unpack_from("<H", head, pe + 4 + 20 + 68)[0]


subsystem = subsystem_of(exe)
print(f"subsystem: {subsystem} ({names.get(subsystem, 'other')})")
bad = []
if subsystem != 2:
    bad.append(f"the program is a {names.get(subsystem, str(subsystem))} program: Windows opens a command window beside it")
out = subprocess.run([exe, "--version"], capture_output=True, text=True, timeout=60)
print("--version:", out.stdout.strip() or "(nothing)", f"(exit {out.returncode})")
if out.returncode != 0 or "AbleCraft" not in out.stdout:
    bad.append("--version printed nothing")
with tempfile.TemporaryDirectory(prefix="ablecraft-check-exe-") as d:
    for to, want in ((">", (True, False)), ("2>", (False, True))):
        log, shown = os.path.join(d, "log.txt"), os.path.join(d, "shown.txt")
        # (CREATE_NO_WINDOW: a console that isn't seen)
        subprocess.run([sys.executable, os.path.abspath(__file__), "--in-a-console", exe, to, log, shown], creationflags=0x08000000, timeout=60)
        said = tuple("no-such-option" in open(f, encoding="utf-8", errors="replace").read() for f in (shown, log))
        print(f"a wrong option with {to} FILE: in the console {said[0]}, in the file {said[1]}")
        if said != want:
            bad.append(f"an error with {to} FILE isn't where it belongs")
# the console program beside it, run as a person would from PowerShell (not `cmd /c`: cmd waits
# even for a window program, which hides the bug)
cli = os.path.join(os.path.dirname(exe), "ablecraft-cli.exe")
if not os.path.exists(cli):
    bad.append("no ablecraft-cli.exe beside it")
else:
    cs = subsystem_of(cli)
    print(f"cli subsystem: {cs} ({names.get(cs, 'other')})")
    if cs != 3:
        bad.append("ablecraft-cli.exe isn't a console program")
    # (an apostrophe in the folder's name doubled, as PowerShell reads one inside quotes - #1674)
    quoted = cli.replace("'", "''")
    ps = lambda args: subprocess.run(["powershell", "-NoProfile", "-Command", f"& '{quoted}' {args}; exit $LASTEXITCODE"], capture_output=True, text=True, timeout=120)
    v = ps("--version")
    print("cli --version:", v.stdout.strip() or "(nothing)", f"(exit {v.returncode})")
    if v.returncode != 0 or "AbleCraft" not in v.stdout:
        bad.append("ablecraft-cli --version printed nothing in PowerShell")
    f = ps("--no-such-option")
    print(f"cli with a wrong option: exit {f.returncode}")
    if f.returncode == 0:
        bad.append("a failing command line through ablecraft-cli ended with exit code 0 in PowerShell")
print("FAIL: " + "; ".join(bad) if bad else "PASS")
sys.exit(1 if bad else 0)
