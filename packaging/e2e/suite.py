"""Checks shared by the install tests: e2e.py (the artifacts of a build, before anything is
published) and verify.py (the published channels, after a release).

An installed tx0 is used the way people and agents use it: check, the hook of a coding
agent, fix, the language server and the tool server over stdio, watch, ui in a terminal,
setup and doctor. Each install runs in a sandbox of its own, with its own home, cache and
temporary directory, so that whatever tx0 leaves behind after an uninstall can be found.

usage: python packaging/e2e/suite.py use --tx0 PATH --version VERSION
           runs the checks on an installed binary (for `cargo install`)
       python packaging/e2e/suite.py docker --image IMAGE --version VERSION
           runs the checks on a container image (before the release pushes it)

Only the standard library is used. Failures are collected and listed at the end.
"""

import argparse
import base64
import hashlib
import http.server
import json
import os
import queue
import re
import shutil
import signal
import ssl
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
WINDOWS = os.name == "nt"
MACOS = sys.platform == "darwin"
EXE = "tx0.exe" if WINDOWS else "tx0"

# The project: one or two findings per language, two of them with safe fixes, and a
# directory whose name needs percent-encoding in URIs.
SAMPLE = {
    # Only the rules the sample is written for, so that a rule moving between tiers or a new
    # rule does not change what the install tests expect.
    "tx0.toml": '[packs]\n"*" = "off"\n\n[rules]\n' + "".join(f'"{rule}" = "warning"\n' for rule in [
        "tx0/go:redundant-break", "tx0/go:self-assignment", "tx0/java:instantiable-utility-class",
        "tx0/java:self-assignment", "tx0/python:none-comparison", "tx0/python:self-assignment", "tx0/ts:no-var",
        "tx0/ts:self-assignment"]),
    "src/main.go": "package main\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n"
    "\treturn x\n}\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = f(x)\n}\n",
    "src/app.py": "def f(x):\n    x = x\n    return x\n\n\ndef g(a):\n    if a == None:\n        return 1\n"
    "    return 2\n",
    "src/util.js": "function f(a) {\n  if (a == null) { return 1; }\n  var b = a;\n  b = b;\n  return b;\n}\n"
    "module.exports = f;\n",
    "src/g.ts": "export function g(n: number): number {\n  let m = n;\n  m = m;\n  return m;\n}\n",
    "src/Main.java": "class Main {\n    static int f(int x) {\n        x = x;\n        return x;\n    }\n}\n",
    "src/odd dir #1 \u00fc/mod.py": "def h(y):\n    y = y\n    return y\n",
}

ODD = "src/odd dir #1 \u00fc/mod.py"
EXPECTED = {
    ("tx0/java:instantiable-utility-class", "src/Main.java", 1),
    ("tx0/java:self-assignment", "src/Main.java", 3),
    ("tx0/python:self-assignment", "src/app.py", 2),
    ("tx0/python:none-comparison", "src/app.py", 7),
    ("tx0/ts:self-assignment", "src/g.ts", 3),
    ("tx0/go:redundant-break", "src/main.go", 7),
    ("tx0/go:self-assignment", "src/main.go", 14),
    ("tx0/ts:no-var", "src/util.js", 3),
    ("tx0/ts:self-assignment", "src/util.js", 4),
    ("tx0/python:self-assignment", ODD, 2),
}
# After `tx0 fix`: the break, the var and the self-assignments in Go and TypeScript are gone
# (their safe fixes remove the statement); Java and Python have no fix for them.
AFTER_FIX = EXPECTED - {
    ("tx0/go:redundant-break", "src/main.go", 7),
    ("tx0/go:self-assignment", "src/main.go", 14),
    ("tx0/ts:no-var", "src/util.js", 3),
    ("tx0/ts:self-assignment", "src/g.ts", 3),
    ("tx0/ts:self-assignment", "src/util.js", 4),
}

# Tools every version since the first has; later versions may add more.
MCP_TOOLS = {"check", "check_text", "coverage", "explain", "fix", "gate", "metrics", "rules", "status",
             "suppress"}

# A file a coding agent writes, with a finding the hook reports.
AGENT_FILE = "src/agent.go"
AGENT_TEXT = "package main\n\nfunc agent() int {\n\ty := 2\n\ty = y\n\treturn y\n}\n"

failures = []
skipped = []


def check(name):
    """Runs the decorated function as a named check and records whether it failed."""
    def run_(fn):
        started = time.monotonic()
        try:
            fn()
        except Skip as why:
            skipped.append(f"{name}: {why}")
            print(f"skip {name}: {why}", flush=True)
        except Exception as error:  # noqa: BLE001 (every failure is reported, then the next check runs)
            failures.append(name)
            print(f"FAIL {name}: {type(error).__name__}: {error}", flush=True)
        else:
            print(f"ok   {name} ({time.monotonic() - started:.1f}s)", flush=True)
        return fn
    return run_


class Skip(Exception):
    """A check that cannot run here, with the reason; listed at the end, not a failure."""


def expect(condition, message):
    if not condition:
        raise AssertionError(message)


def run(args, cwd=None, env=None, input=None, timeout=120):
    result = subprocess.run(
        [str(a) for a in args], cwd=cwd, env=env, input=input, capture_output=True, timeout=timeout,
    )
    return result.returncode, result.stdout.decode("utf-8", "replace"), result.stderr.decode("utf-8", "replace")


def retry(what, attempt, minutes):
    """Calls attempt() until it returns a true value or the time is up; for registries and
    caches that take a while to show a new version."""
    deadline = time.monotonic() + minutes * 60
    while True:
        result = attempt()
        if result:
            return result
        if time.monotonic() > deadline:
            raise AssertionError(f"{what}: not there after {minutes} minutes")
        print(f"     waiting for {what}", flush=True)
        time.sleep(20)


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def findings_of(json_lines):
    """The (rule, path, line) of each finding in `--format json` output."""
    found = [json.loads(line) for line in json_lines.splitlines() if line.strip()]
    return found, {(f["rule"], f["path"], f["range"]["start_line"]) for f in found}


def finish(tmp=None):
    if tmp is not None:
        shutil.rmtree(tmp, ignore_errors=True)
    if skipped:
        print(f"\n{len(skipped)} checks skipped:", *skipped, sep="\n  ")
    if failures:
        print(f"\n{len(failures)} checks failed:", *failures, sep="\n  ")
        return 1
    print("\nall checks passed")
    return 0


# What the shells that run the install scripts keep in the home directory themselves.
SHELL_FILES = ("AppData/Local/Microsoft/Windows/PowerShell/",)


class Sandbox:
    """A home, a cache, a temporary directory and projects of their own, for one install.

    tx0 finds its cache and configuration where it would on a user's machine (under the
    home directory); nothing of the machine's own home is read or written.
    """

    def __init__(self, root, name):
        self.root = Path(root) / name
        self.home = self.root / "home"
        self.tmp = self.root / "tmp"
        for d in [self.home, self.tmp, self.home / "AppData" / "Roaming", self.home / "AppData" / "Local"]:
            d.mkdir(parents=True, exist_ok=True)
        env = {k: v for k, v in os.environ.items()
               if not k.startswith(("TX0_", "XDG_", "NPM_CONFIG_", "npm_config_", "PIP_"))
               and k not in ("DO_NOT_TRACK", "VIRTUAL_ENV", "PYTHONHOME")}
        env.update(HOME=str(self.home), USERPROFILE=str(self.home), APPDATA=str(self.home / "AppData" / "Roaming"),
                   LOCALAPPDATA=str(self.home / "AppData" / "Local"), TMPDIR=str(self.tmp), TMP=str(self.tmp),
                   TEMP=str(self.tmp), NO_COLOR="1", CI="true",
                   # The package managers keep their own caches out of the home directory.
                   npm_config_cache=str(self.root / "npm-cache"), npm_config_update_notifier="false",
                   npm_config_fund="false", npm_config_audit="false",
                   PIP_CACHE_DIR=str(self.root / "pip-cache"), PIP_DISABLE_PIP_VERSION_CHECK="1",
                   GIT_CONFIG_NOSYSTEM="1", GIT_AUTHOR_NAME="e2e", GIT_AUTHOR_EMAIL="e2e@localhost",
                   GIT_COMMITTER_NAME="e2e", GIT_COMMITTER_EMAIL="e2e@localhost")
        # Tools that find rustup on PATH (pip asks rustc for its version) keep using the
        # machine's toolchains instead of writing into the sandbox's home.
        real_home = Path.home()
        env.setdefault("RUSTUP_HOME", str(real_home / ".rustup"))
        env.setdefault("CARGO_HOME", str(real_home / ".cargo"))
        if WINDOWS:
            env.pop("HOME")
        self.env = env
        self.before = None

    def cache(self):
        """The cache directory as tx0 picks it without TX0_CACHE and XDG_CACHE_HOME."""
        return self.home / ("Library/Caches/tx0" if MACOS else ".cache/tx0")

    def config(self):
        """The configuration directory as tx0 picks it (for credentials and tx0.toml)."""
        if WINDOWS:
            return self.home / "AppData" / "Roaming" / "tx0"
        return self.home / ("Library/Application Support/tx0" if MACOS else ".config/tx0")

    def project(self, name, git=False):
        root = self.root / name
        for rel, text in SAMPLE.items():
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(text.encode("utf-8"))
        if git:
            for args in (["init", "-q"], ["add", "-A"], ["commit", "-q", "-m", "sample"]):
                code, out, err = run(["git", *args], cwd=root, env=self.env)
                expect(code == 0, f"git {args[0]}: {out} {err}")
        return root

    def home_files(self):
        files = {p.relative_to(self.home).as_posix() for p in self.home.rglob("*") if not p.is_dir()}
        return {f for f in files if not f.startswith(SHELL_FILES)}

    def mark(self):
        """Remembers what the home holds before tx0 is installed."""
        self.before = self.home_files()


class Tx0:
    """An installed tx0: the command that starts it, and the directory to put on PATH."""

    def __init__(self, label, command, sandbox, version, bin_dir=None):
        self.label = label
        self.command = [str(c) for c in command]
        self.sandbox = sandbox
        self.version = version
        self.bin_dir = Path(bin_dir) if bin_dir else None

    def env(self, **extra):
        env = dict(self.sandbox.env)
        if self.bin_dir:
            env["PATH"] = str(self.bin_dir) + os.pathsep + env.get("PATH", "")
        for key, value in extra.items():
            if value is None:
                env.pop(key, None)
            else:
                env[key] = value
        return env

    def __call__(self, args, cwd=None, input=None, timeout=180, **extra):
        return run([*self.command, *args], cwd=cwd or self.sandbox.root, env=self.env(**extra), input=input,
                   timeout=timeout)


def hook_input(root, path, tool="Write"):
    """The JSON a Claude Code PostToolUse hook gets on standard input."""
    return json.dumps({
        "session_id": "e2e", "transcript_path": "", "cwd": str(root), "hook_event_name": "PostToolUse",
        "tool_name": tool, "tool_input": {"file_path": str(path), "content": "..."},
    }).encode()


def use_suite(t, full=True):
    """What a person or an agent does with an installed tx0, as checks named after t.label."""
    sb = t.sandbox
    name = t.label

    @check(f"{name}: tx0 --version is {t.version}")
    def _():
        code, out, err = t(["--version"])
        expect(code == 0 and out == f"tx0 {t.version}\n", f"{code} {out!r} {err!r}")

    @check(f"{name}: tx0 check reports the known findings and exits with 1")
    def _():
        project = sb.project(f"{name}-check")
        code, out, err = t(["check", "--format", "json"], cwd=project)
        expect(code == 1, f"exit {code}: {err[-2000:]}")
        keys = findings_of(out)[1]
        expect(keys == EXPECTED, f"found {sorted(keys)}")
        code, out, err = t(["check"], cwd=project)
        expect(code == 1 and f"{len(EXPECTED)} findings in 6 files" in out, f"exit {code}: {out[-300:]} {err}")

    @check(f"{name}: tx0 hook reports what an agent wrote and exits with 2")
    def _():
        project = sb.project(f"{name}-hook", git=True)
        (project / AGENT_FILE).write_text(AGENT_TEXT, encoding="utf-8")
        code, out, err = t(["hook"], cwd=project, input=hook_input(project, project / AGENT_FILE))
        expect(code == 2, f"exit {code}: {out} {err}")
        expect("agent.go" in err and "assigned to itself" in err, f"stderr: {err}")
        expect(out == "", f"stdout: {out!r}")
        code, out, err = t(["hook"], cwd=project,
                           input=b'{"tool_name":"Bash","tool_input":{"command":"ls"}}')
        expect(code == 0 and err == "", f"a command that edits nothing: exit {code}: {err}")

    if not full:
        return

    @check(f"{name}: tx0 fix shows a diff, applies the safe fixes, then has nothing left to do")
    def _():
        project = sb.project(f"{name}-fix")
        before = {rel: (project / rel).read_bytes() for rel in SAMPLE}
        code, out, err = t(["fix", "--dry-run", "--diff"], cwd=project)
        expect(code == 0, f"dry run exit {code}: {err}")
        expect("-\t\tbreak\n" in out and "+  let b = a;\n" in out, out)
        expect(all((project / rel).read_bytes() == text for rel, text in before.items()), "a dry run wrote")
        code, out, err = t(["fix"], cwd=project)
        expect(code == 0 and "5 fixes applied in 3 files" in out, f"exit {code}: {out} {err}")
        code, out, _ = t(["check", "--format", "json"], cwd=project)
        expect(code == 1 and findings_of(out)[1] == AFTER_FIX, f"after fix: {sorted(findings_of(out)[1])}")
        code, out, err = t(["fix"], cwd=project)
        expect(code == 0 and out == "0 fixes applied in 0 files\n", f"exit {code}: {out!r} {err}")

    @check(f"{name}: tx0 mcp answers initialize, tools/list and a check over stdio")
    def _():
        mcp_handshake(t.command, sb.project(f"{name}-mcp"), t.env(), check_call=True, version=t.version)

    @check(f"{name}: tx0 lsp initializes, reports an opened file and shuts down")
    def _():
        project = sb.project(f"{name}-lsp")
        session = Session([*t.command, "lsp"], project, t.env(), framed=True)
        try:
            session.send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "processId": None, "rootUri": project.as_uri(), "capabilities": {}}})
            reply = session.reply(1, timeout=60)
            expect(reply["result"]["serverInfo"]["name"] == "tx0", reply)
            session.send({"jsonrpc": "2.0", "method": "initialized", "params": {}})
            for rel, language in [("src/main.go", "go"), (ODD, "python")]:
                uri = (project / rel).as_uri()
                session.send({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {
                    "uri": uri, "languageId": language, "version": 1, "text": SAMPLE[rel]}}})
                published = session.notification(
                    "textDocument/publishDiagnostics", lambda p, uri=uri: p["uri"] == uri and p["diagnostics"])
                codes = sorted(d.get("code") for d in published["diagnostics"])
                want = sorted(rule for rule, path, _ in EXPECTED if path == rel)
                expect(codes == want, f"{rel}: {codes}, expected {want}")
            session.send({"jsonrpc": "2.0", "id": 2, "method": "shutdown"})
            expect(session.reply(2).get("result", "missing") is None, "shutdown has no null result")
            session.send({"jsonrpc": "2.0", "method": "exit"})
        finally:
            code = session.close()
        expect(code == 0, f"the server exited with {code}: {session.stderr()}")

    @check(f"{name}: tx0 watch shows a file an editor adds")
    def _():
        project = sb.project(f"{name}-watch")
        process = subprocess.Popen([*t.command, "watch"], cwd=project, env=t.env(), stdin=subprocess.PIPE,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, **new_group())
        lines = queue.Queue()

        def read():
            for line in iter(process.stdout.readline, b""):
                lines.put(line)

        threading.Thread(target=read, daemon=True).start()
        seen = []

        def wait(test, what, timeout=60):
            deadline = time.monotonic() + timeout
            while time.monotonic() < deadline:
                try:
                    line = lines.get(timeout=1).decode("utf-8", "replace").rstrip()
                except queue.Empty:
                    expect(process.poll() is None, f"watch ended with {process.returncode}: {seen}")
                    continue
                seen.append(line)
                if test(line):
                    return
            raise AssertionError(f"no {what} from watch: {seen}")

        try:
            wait(lambda line: line.startswith("watching "), "first line")
            (project / "src" / "watched.go").write_text(AGENT_TEXT, encoding="utf-8")
            wait(lambda line: "watched.go" in line, "line for the new file")
        finally:
            stop(process)

    @check(f"{name}: tx0 ui starts in a terminal and quits on q")
    def _():
        project = sb.project(f"{name}-ui")
        if WINDOWS:
            code, _, err = t(["ui"], cwd=project)
            expect(code == 2 and "needs a terminal" in err, f"without a terminal: exit {code}: {err}")
            raise Skip("no pseudo-terminal on Windows; checked that it refuses to start without one")
        code, output = in_terminal([*t.command, "ui"], project, t.env(TERM="xterm-256color", NO_COLOR=None),
                                   wait_for="main.go", keys=b"q")
        expect(code == 0, f"exit {code}: {plain(output)[-1500:]}")
        expect(b"\x1b[?1049h" in output and b"\x1b[?1049l" in output, "the alternate screen was not left")

    @check(f"{name}: tx0 setup --dry-run writes nothing, setup writes, doctor passes, setup --undo restores")
    def _():
        project = sb.project(f"{name}-setup", git=True)
        (sb.home / ".claude").mkdir(exist_ok=True)
        home_before = sb.home_files()
        code, out, err = t(["setup", "--dry-run"], cwd=project)
        expect(code == 0, f"dry run exit {code}: {out} {err}")
        expect("+++ b/.mcp.json" in out and out.endswith("Nothing was written (--dry-run).\n"), out[-1500:])
        expect(git_status(project, sb) == "", f"a dry run wrote: {git_status(project, sb)}")
        expect(sb.home_files() == home_before, "a dry run wrote into the home directory")
        code, out, err = t(["setup", "--yes"], cwd=project)
        expect(code == 0 and git_status(project, sb) != "", f"setup exit {code}: {out} {err}")
        code, out, err = t(["doctor"], cwd=project)
        expect(code == 0 and "everything works" in out, f"doctor exit {code}: {out} {err}")
        for line in ["PATH finds the same version at ", "Claude Code is configured", "the tool server answers",
                     "the hook reports a finding in an edited file"]:
            expect(line in out, f"doctor does not say {line!r}: {out}")
        code, out, err = t(["setup", "--undo"], cwd=project)
        expect(code == 0, f"undo exit {code}: {out} {err}")
        expect(git_status(project, sb) == "", f"setup --undo left: {git_status(project, sb)}")

    @check(f"{name}: tx0 doctor without a setup")
    def _():
        code, out, err = t(["doctor"], cwd=sb.project(f"{name}-doctor"))
        # "tx0 works; see the N warnings above" when a client on the machine is not set up
        expect(code == 0 and ("everything works" in out or "tx0 works" in out), f"exit {code}: {out} {err}")

    @check(f"{name}: the notice of a newer version shows in a terminal, never in hooks or CI")
    def _():
        code, out, _ = t(["help"])
        if "TX0_NO_UPDATE_CHECK" not in out:
            raise Skip("this build has no update check")
        if WINDOWS:
            raise Skip("no pseudo-terminal on Windows")
        project = sb.project(f"{name}-notice", git=True)
        # A check of today that found 999.0.0: no request goes out, and the notice is due.
        cache = sb.cache()
        cache.mkdir(parents=True, exist_ok=True)
        (cache / "update-check").write_text(f"checked {int(time.time())}\nlatest 999.0.0\n")
        quiet = dict(CI=None, GITHUB_ACTIONS=None, TX0_NO_UPDATE_CHECK=None, NO_COLOR=None, TERM="xterm-256color")
        notice = b"999.0.0 is available"
        _, output = in_terminal([*t.command, "check"], project, t.env(**quiet))
        expect(notice in plain(output).encode(), f"no notice in a terminal: {plain(output)[-800:]}")
        _, output = in_terminal([*t.command, "check"], project, t.env(**dict(quiet, CI="true")))
        expect(notice not in plain(output).encode(), "a notice with CI set")
        (project / AGENT_FILE).write_text(AGENT_TEXT, encoding="utf-8")
        code, out, err = t(["hook"], cwd=project, input=hook_input(project, project / AGENT_FILE),
                           **dict(quiet, TX0_DAEMON="ask"))
        expect(code == 2 and "is available" not in out + err, f"hook: exit {code}: {err}")


def mcp_handshake(command, project, env, check_call=False, version=None):
    session = Session([*command, "mcp"], project, env, framed=False)
    try:
        session.send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "e2e", "version": "1"}}})
        reply = session.reply(1, timeout=60)
        expect(reply["result"]["serverInfo"]["name"] == "tx0", reply)
        if version:
            expect(reply["result"]["serverInfo"].get("version") == version, reply["result"]["serverInfo"])
        session.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        session.send({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        names = {tool["name"] for tool in session.reply(2)["result"]["tools"]}
        expect(MCP_TOOLS <= names, f"tools: {sorted(names)}, missing {sorted(MCP_TOOLS - names)}")
        if check_call:
            session.send({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                          "params": {"name": "check", "arguments": {}}})
            result = session.reply(3, timeout=120)["result"]
            found = result["structuredContent"]["findings"]
            expect(len(found) == len(EXPECTED), f"{len(found)} findings: {result['content'][0]['text'][:300]}")
    finally:
        code = session.close()
    expect(code == 0, f"the server exited with {code}: {session.stderr()}")


def git_status(project, sb):
    code, out, err = run(["git", "status", "--porcelain", "--untracked-files=all"], cwd=project, env=sb.env)
    expect(code == 0, f"git status: {err}")
    return out.strip()


def new_group():
    """Popen arguments that start a process in a group of its own, to stop it with its children."""
    if WINDOWS:
        return {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP}
    return {"start_new_session": True}


def stop(process):
    """Ends a process started with new_group() and everything it started (an npm launcher
    starts node, which starts tx0)."""
    if process.poll() is None:
        if WINDOWS:
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
        else:
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
    try:
        process.wait(timeout=30)
    except subprocess.TimeoutExpired:
        if not WINDOWS:
            os.killpg(process.pid, signal.SIGKILL)
        process.kill()
        process.wait()


ANSI = re.compile(rb"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[()][A-Z0-9]|[=>78])")


def plain(output):
    return ANSI.sub(b"", output).decode("utf-8", "replace")


# What a terminal answers to the queries programs send it.
TERMINAL_ANSWERS = [
    (b"\x1b]11;?", b"\x1b]11;rgb:0000/0000/0000\x1b\\"),
    (b"\x1b[6n", b"\x1b[1;1R"),
    (b"\x1b[c", b"\x1b[?62;22c"),
]


def in_terminal(command, cwd, env, wait_for=None, keys=None, timeout=60):
    """Runs a command in a pseudo-terminal of 120x36. Answers the terminal queries a program
    may wait for; once wait_for shows (or after a few seconds without it), types keys.
    Returns the exit code and everything the program wrote."""
    import fcntl
    import pty
    import select
    import struct
    import termios

    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 36, 120, 0, 0))
    process = subprocess.Popen(command, cwd=cwd, env=env, stdin=slave, stdout=slave, stderr=slave,
                               start_new_session=True)
    os.close(slave)
    output = b""
    answered = 0
    typed = keys is None
    started = time.monotonic()
    deadline = started + timeout
    try:
        while time.monotonic() < deadline:
            ready, _, _ = select.select([master], [], [], 0.1)
            if ready:
                try:
                    data = os.read(master, 65536)
                except OSError:
                    data = b""
                if not data:
                    if process.poll() is not None:
                        break
                    continue
                output += data
                # The colors, the cursor position and the device attributes, answered in the
                # order they were asked, as a terminal answers them.
                while True:
                    asked = [(output.find(query, answered), query, answer) for query, answer in TERMINAL_ANSWERS]
                    asked = [found for found in asked if found[0] >= 0]
                    if not asked:
                        break
                    at, query, answer = min(asked)
                    os.write(master, answer)
                    answered = at + len(query)
            elif process.poll() is not None:
                break
            if not typed and ((wait_for and wait_for.encode() in plain(output).encode())
                              or time.monotonic() - started > 15):
                time.sleep(0.5)
                os.write(master, keys)
                typed = True
        else:
            raise AssertionError(f"still running after {timeout}s: {plain(output)[-1500:]}")
        code = process.wait(timeout=30)
    finally:
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()
        os.close(master)
    return code, output


def docker_suite(label, image, sb, version):
    """The image run on a mounted project, as the README shows it."""
    def docker(args, project, input=None, interactive=False):
        flags = ["-i"] if interactive or input is not None else []
        return run(["docker", "run", "--rm", *flags, "-v", f"{project}:/src", image, *args], input=input,
                   timeout=300)

    @check(f"{label}: --version is {version}")
    def _():
        code, out, err = run(["docker", "run", "--rm", image, "--version"], timeout=300)
        expect(code == 0 and out == f"tx0 {version}\n", f"{code} {out!r} {err!r}")

    @check(f"{label}: check on a mounted project reports the known findings and writes nothing into it")
    def _():
        project = sb.project(f"{label}-check")
        before = sorted(str(p.relative_to(project)) for p in project.rglob("*"))
        code, out, err = docker(["check", "--format", "json"], project)
        expect(code == 1 and findings_of(out)[1] == EXPECTED, f"exit {code}: {out[:500]} {err}")
        after = sorted(str(p.relative_to(project)) for p in project.rglob("*"))
        expect(before == after, f"the container wrote into the project: {set(after) - set(before)}")

    @check(f"{label}: hook reports what an agent wrote and exits with 2")
    def _():
        project = sb.project(f"{label}-hook")
        (project / AGENT_FILE).write_text(AGENT_TEXT, encoding="utf-8")
        payload = json.dumps({"session_id": "e2e", "cwd": "/src", "hook_event_name": "PostToolUse",
                              "tool_name": "Write", "tool_input": {"file_path": f"/src/{AGENT_FILE}"}}).encode()
        code, out, err = docker(["hook"], project, input=payload)
        expect(code == 2 and "assigned to itself" in err, f"exit {code}: {out} {err}")

    @check(f"{label}: mcp answers initialize and tools/list over stdio")
    def _():
        project = sb.project(f"{label}-mcp")
        mcp_handshake(["docker", "run", "--rm", "-i", "-v", f"{project}:/src", image], project, sb.env,
                      version=version)


def leftovers(label, sb, removed):
    """After an uninstall: tx0 is gone from PATH, and the home holds nothing new but the
    documented cache and configuration directories, which can then be removed as well."""
    @check(f"{label}: after the uninstall, tx0 is gone and only the documented cache and configuration remain")
    def _():
        for path in removed:
            expect(not Path(path).exists(), f"{path} is still there")
            if Path(path).name in (EXE, "tx0", "tx0.cmd"):
                found = shutil.which("tx0", path=str(Path(path).parent))
                expect(found is None, f"PATH still finds {found}")
        expect(sb.before is not None, "the home was not marked before the install")
        documented = [sb.cache(), sb.config()]
        new = sorted(sb.home_files() - sb.before)
        stray = [f for f in new if not any((sb.home / f).is_relative_to(d) for d in documented)]
        expect(not stray, f"left in the home directory: {stray[:20]}")
        for d in documented:
            shutil.rmtree(d, ignore_errors=True)
        expect(sb.home_files() - sb.before == set(), "the documented directories did not hold everything")
        stray = [p.name for p in sb.tmp.iterdir() if "tx0" in p.name]
        expect(not stray, f"left in the temporary directory: {stray}")


# Servers: a static HTTPS mirror for the install scripts, an npm registry and a Python
# package index, each on 127.0.0.1 and serving only what the test puts there.


def certificate(directory):
    """A self-signed certificate for 127.0.0.1, made with the openssl command."""
    directory.mkdir(parents=True)
    openssl = shutil.which("openssl")
    if openssl is None and WINDOWS:
        git_openssl = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Git" / "usr" / "bin" / "openssl.exe"
        openssl = str(git_openssl) if git_openssl.exists() else None
    expect(openssl, "no openssl command")
    config = directory / "openssl.cnf"
    config.write_text(
        "[req]\ndistinguished_name = dn\nx509_extensions = ext\nprompt = no\n"
        "[dn]\nCN = 127.0.0.1\n"
        "[ext]\nsubjectAltName = IP:127.0.0.1, DNS:localhost\nbasicConstraints = critical, CA:TRUE\n"
        "keyUsage = critical, digitalSignature, keyEncipherment, keyCertSign\nextendedKeyUsage = serverAuth\n"
    )
    cert, key = directory / "cert.pem", directory / "key.pem"
    code, out, err = run([openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
                          "-config", config, "-keyout", key, "-out", cert])
    expect(code == 0, f"openssl: {out} {err}")
    return cert, key


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format, *args):
        pass


def serve(handler, tls=None):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    if tls:
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(*tls)
        server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    scheme = "https" if tls else "http"
    return server, f"{scheme}://127.0.0.1:{server.server_address[1]}"


def static_server(directory, tls=None):
    return serve(lambda *a, **k: Quiet(*a, directory=str(directory), **k), tls)


def npm_registry(tarballs, latest):
    """A registry that serves the packages in the given npm tarballs, as npm asks for them:
    a document per package (/@tx0%2fcli) and the tarballs; `latest` is the dist-tag."""
    packages = {}
    files = {}
    for tarball in tarballs:
        tarball = Path(tarball)
        with tarfile.open(tarball) as t:
            manifest = json.load(t.extractfile("package/package.json"))
        data = tarball.read_bytes()
        files[tarball.name] = data
        manifest["_file"] = tarball.name
        manifest["_shasum"] = hashlib.sha1(data).hexdigest()
        manifest["_integrity"] = "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode()
        packages.setdefault(manifest["name"], {})[manifest["version"]] = manifest

    class Registry(Quiet):
        def do_GET(self):
            path = urllib.parse.unquote(self.path.split("?")[0]).lstrip("/")
            if path.startswith("-/files/") and path[8:] in files:
                return self.answer(files[path[8:]], "application/octet-stream")
            if path in packages:
                base = f"http://{self.headers['Host']}"
                versions = {}
                for version, manifest in packages[path].items():
                    entry = {k: v for k, v in manifest.items() if not k.startswith("_")}
                    entry["dist"] = {"tarball": f"{base}/-/files/{manifest['_file']}",
                                     "shasum": manifest["_shasum"], "integrity": manifest["_integrity"]}
                    versions[version] = entry
                tag = latest if latest in versions else max(versions)
                body = json.dumps({"name": path, "dist-tags": {"latest": tag}, "versions": versions})
                return self.answer(body.encode(), "application/json")
            self.send_error(404)

        def answer(self, body, kind):
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    return serve(Registry)


def python_index(wheels):
    """A simple repository (PEP 503) with the given wheels of the project tx0."""
    files = {Path(w).name: Path(w).read_bytes() for w in wheels}

    class Index(Quiet):
        def do_GET(self):
            path = self.path.split("?")[0]
            if path.rstrip("/") == "/simple/tx0":
                links = "".join(f'<a href="/files/{n}#sha256={hashlib.sha256(d).hexdigest()}">{n}</a>\n'
                                for n, d in files.items())
                body = f"<!DOCTYPE html><html><body>\n{links}</body></html>\n".encode()
                kind = "text/html"
            elif path.startswith("/files/") and path[7:] in files:
                body, kind = files[path[7:]], "application/octet-stream"
            else:
                return self.send_error(404)
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    return serve(Index)


class Session:
    """A server on stdio: messages go in as JSON lines or with Content-Length headers."""

    def __init__(self, command, cwd, env, framed):
        self.framed = framed
        self.process = subprocess.Popen([str(c) for c in command], cwd=cwd, env=env, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.messages = queue.Queue()
        self.pending = []
        self.err = []
        threading.Thread(target=self._read, daemon=True).start()
        threading.Thread(target=lambda: self.err.append(self.process.stderr.read()), daemon=True).start()

    def _read(self):
        out = self.process.stdout
        try:
            while True:
                if self.framed:
                    length = None
                    while True:
                        line = out.readline()
                        if not line:
                            return
                        if line in (b"\r\n", b"\n"):
                            break
                        key, _, value = line.decode("ascii").partition(":")
                        if key.lower() == "content-length":
                            length = int(value)
                    body = out.read(length)
                else:
                    body = out.readline()
                    if not body:
                        return
                    if not body.strip():
                        continue
                self.messages.put(json.loads(body))
        finally:
            self.messages.put(None)

    def send(self, message):
        body = json.dumps(message).encode()
        data = b"Content-Length: %d\r\n\r\n%s" % (len(body), body) if self.framed else body + b"\n"
        self.process.stdin.write(data)
        self.process.stdin.flush()

    def _next(self, test, timeout):
        for i, message in enumerate(self.pending):
            if test(message):
                return self.pending.pop(i)
        deadline = time.monotonic() + timeout
        while True:
            left = deadline - time.monotonic()
            expect(left > 0, "no answer in time")
            try:
                message = self.messages.get(timeout=left)
            except queue.Empty:
                raise AssertionError("no answer in time") from None
            expect(message is not None, f"the server ended: {self.stderr()}")
            if test(message):
                return message
            self.pending.append(message)

    def reply(self, id, timeout=30):
        return self._next(lambda m: m.get("id") == id and "method" not in m, timeout)

    def notification(self, method, test, timeout=60):
        return self._next(lambda m: m.get("method") == method and test(m.get("params", {})), timeout)["params"]

    def close(self):
        try:
            self.process.stdin.close()
        except OSError:
            pass
        try:
            return self.process.wait(timeout=30)
        except subprocess.TimeoutExpired:
            self.process.kill()
            return "killed after 30s"

    def stderr(self):
        time.sleep(0.2)
        return b"".join(self.err).decode("utf-8", "replace")[-2000:]


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    use = sub.add_parser("use", help="the checks of an installed binary")
    use.add_argument("--tx0", required=True)
    use.add_argument("--version", required=True)
    image = sub.add_parser("docker", help="the checks of a container image")
    image.add_argument("--image", required=True)
    image.add_argument("--version", required=True)
    args = parser.parse_args()
    tmp = Path(tempfile.mkdtemp(prefix="tx0-use-")).resolve()
    sb = Sandbox(tmp, args.command)
    if args.command == "use":
        binary = Path(args.tx0).resolve()
        use_suite(Tx0("installed", [binary], sb, args.version, bin_dir=binary.parent))
    else:
        docker_suite("image", args.image, sb, args.version)
    return finish(tmp)


if __name__ == "__main__":
    sys.exit(main())
