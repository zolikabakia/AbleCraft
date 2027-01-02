"""For the MCP check scripts (tools/mcp-check.py, tools/mcp-batch-undo-check.py): AbleCraft started
in a home of its own with MCP on, so nothing of the person's own settings is touched (#902)."""
import contextlib, os, shutil, socket, subprocess, sys, tempfile, time


@contextlib.contextmanager
def started(run, prefix, port, level, confirm, rate, args=(), env_extra=None):
    """Starts `run` (the AbleCraft command) in a new home (a temporary folder named `prefix`...)
    whose config.toml turns MCP on at `port` with a new token, the access `level`, `confirm` and
    `rate` calls a minute (AbleCraft itself given `args` more, and `env_extra` in its environment
    only); waits up to 30 s for the port to answer (FAIL and exit when it never
    does) and yields (home, token, env). On the way out AbleCraft is ended and the home removed
    with it (#112)."""
    home = tempfile.mkdtemp(prefix=prefix)
    app = None
    # (from here on the home goes however it ends: a wrong program path left it, with its token - #1865)
    try:
        token = os.urandom(32).hex()
        with open(os.path.join(home, "config.toml"), "w") as f:
            f.write(f'schema_version = 1\nmcp_enabled = true\nmcp_port = {port}\nmcp_token = "{token}"\nmcp_level = {level}\nmcp_confirm = {"true" if confirm else "false"}\nmcp_rate_per_min = {rate}\n')
        env = dict(os.environ, ABLECRAFT_HOME=home, ABLECRAFT_MULTI="1")
        app = subprocess.Popen(list(run) + list(args), env=dict(env, **(env_extra or {})), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(60):
            try:
                socket.create_connection(("127.0.0.1", port), timeout=1).close()
                break
            except OSError:
                time.sleep(0.5)
        else:
            sys.exit("FAIL: AbleCraft did not start (no MCP server on its port)")
        yield home, token, env
    finally:
        if app is not None:
            app.kill()
            try:
                app.wait(timeout=10)
            except Exception:
                pass
        shutil.rmtree(home, ignore_errors=True)
