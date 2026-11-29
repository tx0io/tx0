"""Tests a release archive of tx0 end to end, on the system it was built for.

usage: python packaging/e2e/e2e.py --version VERSION --target TARGET --dist DIR
           --npm-main DIR --out DIR [--docker]

Everything runs from the archive in DIR, never from a build tree: the archive is checked
against its .sha256 and unpacked, and the binary is run on a small project with known
findings in several languages (check in every format, SARIF checked against the structure
SARIF 2.1.0 prescribes, fix and fix again, the MCP and LSP servers over stdio). The
installer of the system installs the archive from a local HTTPS server, and a damaged
archive is refused. The wheel and the npm platform package are built around the binary and
installed the way users install them; they are left in OUT/wheel and OUT/npm for the
release. With --docker, the container image is built for this machine and run on the
project.

Only the standard library is used. Failures are collected and listed at the end.
"""

import argparse
import hashlib
import http.server
import json
import os
import queue
import re
import shutil
import ssl
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import urllib.parse
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
WINDOWS = os.name == "nt"
EXE = "tx0.exe" if WINDOWS else "tx0"

# The project: one or two findings per language, two of them with safe fixes, and a
# directory whose name needs percent-encoding in URIs.
SAMPLE = {
    # The strict tier, without the Python rules on docstrings and annotations, which would
    # report every function of the sample.
    "tx0.toml": 'tier = "strict"\n\n[rules]\n"tx0/python:undocumented-module" = "off"\n'
    '"tx0/python:undocumented-function" = "off"\n"tx0/python:missing-parameter-annotation" = "off"\n'
    '"tx0/python:missing-return-annotation" = "off"\n',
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
# After `tx0 fix`: the break and the var are gone, and main.go is a line shorter.
AFTER_FIX = (EXPECTED - {
    ("tx0/go:redundant-break", "src/main.go", 7),
    ("tx0/go:self-assignment", "src/main.go", 14),
    ("tx0/ts:no-var", "src/util.js", 3),
}) | {("tx0/go:self-assignment", "src/main.go", 13)}

MCP_TOOLS = {"check", "check_text", "coverage", "explain", "fix", "gate", "metrics", "rules", "status",
             "suppress"}

failures = []


def check(name):
    """Runs the decorated function as a named check and records whether it failed."""
    def run(fn):
        started = time.monotonic()
        try:
            fn()
        except Exception as error:  # noqa: BLE001: every failure is reported, then the next check runs
            failures.append(name)
            print(f"FAIL {name}: {type(error).__name__}: {error}", flush=True)
        else:
            print(f"ok   {name} ({time.monotonic() - started:.1f}s)", flush=True)
        return fn
    return run


def expect(condition, message):
    if not condition:
        raise AssertionError(message)


def run(args, cwd=None, env=None, input=None, timeout=120):
    result = subprocess.run(
        [str(a) for a in args], cwd=cwd, env=env, input=input, capture_output=True, timeout=timeout,
    )
    return result.returncode, result.stdout.decode("utf-8", "replace"), result.stderr.decode("utf-8", "replace")


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


class Context:
    def __init__(self, args):
        self.version = args.version
        self.target = args.target
        self.tag = f"v{args.version}"
        self.name = f"tx0-{self.tag}-{args.target}"
        self.windows_target = "windows" in args.target
        self.archive = Path(args.dist).resolve() / (self.name + (".zip" if self.windows_target else ".tar.gz"))
        self.npm_main = Path(args.npm_main).resolve()
        self.out = Path(args.out).resolve()
        self.tmp = Path(tempfile.mkdtemp(prefix="tx0-e2e-")).resolve()
        self.binary = self.tmp / "unpacked" / self.name / EXE
        # Everything tx0 writes outside the project stays in the temporary directory.
        home = self.tmp / "home"
        home.mkdir()
        self.env = dict(os.environ, TX0_CACHE=str(self.tmp / "cache"), HOME=str(home), USERPROFILE=str(home),
                        XDG_CACHE_HOME=str(home / ".cache"), NO_COLOR="1")

    def project(self, name):
        root = self.tmp / name
        for rel, text in SAMPLE.items():
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(text.encode("utf-8"))
        return root

    def tx0(self, args, cwd, input=None, timeout=120):
        return run([self.binary, *args], cwd=cwd, env=self.env, input=input, timeout=timeout)


def findings_of(json_lines):
    """The (rule, path, line) of each finding in `--format json` output."""
    found = [json.loads(line) for line in json_lines.splitlines() if line.strip()]
    return found, {(f["rule"], f["path"], f["range"]["start_line"]) for f in found}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--dist", required=True)
    parser.add_argument("--npm-main", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--docker", action="store_true")
    args = parser.parse_args()
    ctx = Context(args)
    print(f"testing {ctx.archive} in {ctx.tmp}", flush=True)

    @check("archive matches its SHA-256 sum and unpacks")
    def _():
        line = Path(str(ctx.archive) + ".sha256").read_text().split()
        expect(line[0] == sha256(ctx.archive), "the sum does not match")
        expect(line[1].lstrip("*") == ctx.archive.name, f"the sum names {line[1]}")
        dest = ctx.tmp / "unpacked"
        if ctx.windows_target:
            with zipfile.ZipFile(ctx.archive) as z:
                z.extractall(dest)
        else:
            with tarfile.open(ctx.archive) as t:
                t.extractall(dest, filter="data")
        names = sorted(p.name for p in (dest / ctx.name).iterdir())
        expect(names == sorted([EXE, "LICENSE-APACHE", "LICENSE-MIT", "README.md", "THIRD_PARTY.md"]), f"contents: {names}")
        expect(WINDOWS or os.access(ctx.binary, os.X_OK), "the binary is not executable")

    if failures:
        return finish(ctx)

    @check("tx0 --version")
    def _():
        code, out, err = ctx.tx0(["--version"], ctx.tmp)
        expect(code == 0 and out == f"tx0 {ctx.version}\n", f"{code} {out!r} {err!r}")

    project = ctx.project("project")

    @check("tx0 check reports the known findings and exits with 1")
    def _():
        code, out, err = ctx.tx0(["check"], project)
        expect(code == 1, f"exit {code}: {err}")
        for rule, path, line in EXPECTED:
            expect(f"[{rule}]" in out and f"--> {path}:{line}:" in out, f"missing {rule} at {path}:{line}\n{out}")
        expect(f"{len(EXPECTED)} findings in 6 files; 6 files checked" in out, out[-300:])

    @check("tx0 check --format json is complete and stable")
    def _():
        code, first, err = ctx.tx0(["check", "--format", "json"], project)
        expect(code == 1, f"exit {code}: {err}")
        found, keys = findings_of(first)
        expect(keys == EXPECTED, f"found {sorted(keys)}")
        expect(len({f["id"] for f in found}) == len(found), "ids repeat")
        expect(len({f["identity"] for f in found}) == len(found), "identities repeat")
        code, second, _ = ctx.tx0(["check", "--format", "json"], project)
        expect(second == first, "a second run differs from the first")

    @check("tx0 check --format agent")
    def _():
        code, out, err = ctx.tx0(["check", "--format", "agent"], project)
        expect(code == 1, f"exit {code}: {err}")
        expect(out.startswith(f"tx0: {len(EXPECTED)} findings"), out[:200])

    @check("tx0 check --format sarif is valid SARIF 2.1.0")
    def _():
        code, out, err = ctx.tx0(["check", "--format", "sarif"], project)
        expect(code == 1, f"exit {code}: {err}")
        validate_sarif(json.loads(out), ctx.version)

    @check("tx0 fix applies the safe fixes, then has nothing left to do")
    def _():
        before = {rel: (project / rel).read_bytes() for rel in SAMPLE}
        code, out, err = ctx.tx0(["fix", "--dry-run", "--diff"], project)
        expect(code == 0, f"dry run exit {code}: {err}")
        expect("-\t\tbreak\n" in out and "+  let b = a;\n" in out, out)
        expect(all((project / rel).read_bytes() == text for rel, text in before.items()), "a dry run wrote")
        code, out, err = ctx.tx0(["fix"], project)
        expect(code == 0 and "2 fixes applied in 2 files" in out, f"exit {code}: {out} {err}")
        go = (project / "src/main.go").read_bytes()
        js = (project / "src/util.js").read_bytes()
        expect(b"break" not in go and b"let b = a;" in js, f"{go!r} {js!r}")
        expect(b"\r" not in go + js, "fix changed the line endings")
        code, out, _ = ctx.tx0(["check", "--format", "json"], project)
        expect(code == 1 and findings_of(out)[1] == AFTER_FIX, f"after fix: {sorted(findings_of(out)[1])}")
        code, out, err = ctx.tx0(["fix"], project)
        expect(code == 0 and out == "0 fixes applied in 0 files\n", f"exit {code}: {out!r} {err}")

    @check("tx0 mcp answers initialize, tools/list and a check over stdio")
    def _():
        fresh = ctx.project("mcp")
        session = Session([ctx.binary, "mcp"], fresh, ctx.env, framed=False)
        try:
            session.send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": {"name": "e2e", "version": "1"}}})
            reply = session.reply(1)
            expect(reply["result"]["serverInfo"]["name"] == "tx0", reply)
            expect(reply["result"]["serverInfo"].get("version") == ctx.version, reply["result"]["serverInfo"])
            expect("tools" in reply["result"]["capabilities"], reply)
            session.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
            session.send({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
            names = {tool["name"] for tool in session.reply(2)["result"]["tools"]}
            expect(names == MCP_TOOLS, f"tools: {sorted(names)}")
            session.send({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                          "params": {"name": "check", "arguments": {}}})
            result = session.reply(3, timeout=60)["result"]
            found = result["structuredContent"]["findings"]
            expect(len(found) == len(EXPECTED), f"{len(found)} findings: {result['content'][0]['text'][:300]}")
        finally:
            code = session.close()
        expect(code == 0, f"the server exited with {code}: {session.stderr()}")

    @check("tx0 lsp initializes, reports an opened file and shuts down")
    def _():
        fresh = ctx.project("lsp")
        session = Session([ctx.binary, "lsp"], fresh, ctx.env, framed=True)
        try:
            session.send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "processId": None, "rootUri": fresh.as_uri(), "capabilities": {}}})
            reply = session.reply(1)
            expect(reply["result"]["serverInfo"]["name"] == "tx0", reply)
            expect("textDocumentSync" in reply["result"]["capabilities"], reply)
            session.send({"jsonrpc": "2.0", "method": "initialized", "params": {}})
            for rel, language in [("src/main.go", "go"), (ODD, "python")]:
                uri = (fresh / rel).as_uri()
                text = SAMPLE[rel]
                session.send({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {
                    "uri": uri, "languageId": language, "version": 1, "text": text}}})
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

    installer(ctx)
    real_trees(ctx)
    wheel(ctx)
    npm(ctx)
    if args.docker:
        docker(ctx)
    return finish(ctx)


# Real projects at fixed tags, small to large. The shipped binary is built with whole-program
# and profile-guided optimization, which the tests of the debug build do not exercise; a crash
# on real code blocks the release. vim and hibernate-orm are large enough to have shown
# allocator faults that the small trees did not.
REAL_TREES = [
    ("cJSON", "https://github.com/DaveGamble/cJSON.git", "v1.7.18", "*.c"),
    ("lz4", "https://github.com/lz4/lz4.git", "v1.10.0", "*.c"),
    ("htop", "https://github.com/htop-dev/htop.git", "3.3.0", "*.c"),
    ("vim", "https://github.com/vim/vim.git", "v9.1.0000", "*.c"),
    ("hibernate-orm", "https://github.com/hibernate/hibernate-orm.git", "6.6.0", "*.java"),
]


def real_trees(ctx):
    for name, url, tag, sources in REAL_TREES:
        @check(f"tx0 check --tier all, tx0 hook and tx0 mcp on {name} {tag}")
        def _(name=name, url=url, tag=tag, sources=sources):
            tree = ctx.tmp / "real" / name
            code, _, err = run(["git", "clone", "--quiet", "--depth", "1", "--branch", tag, url, tree], timeout=300)
            expect(code == 0, f"git clone: {err}")
            env = dict(ctx.env, TX0_CACHE=str(ctx.tmp / "real" / f"{name}-cache"))
            for attempt in ("cold", "cached"):
                code, out, err = run([ctx.binary, "check", "--tier", "all", "--format", "json", tree],
                                     cwd=tree, env=env, timeout=1800)
                expect(code in (0, 1), f"check ({attempt}) exited with {code}: {err[-2000:]}")
                expect(out.strip(), f"check ({attempt}) printed nothing")
            source = next(tree.rglob(sources))
            code, _, err = run([ctx.binary, "hook", source], cwd=tree, env=env, timeout=120)
            expect(code in (0, 2), f"hook exited with {code}: {err[-2000:]}")
            session = Session([ctx.binary, "mcp"], tree, env, framed=False)
            try:
                session.send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                    "protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": "e2e", "version": "1"}}})
                expect(session.reply(1)["result"]["serverInfo"]["name"] == "tx0", "no initialize reply")
            finally:
                code = session.close()
            expect(code == 0, f"the server exited with {code}: {session.stderr()}")


def finish(ctx):
    shutil.rmtree(ctx.tmp, ignore_errors=True)
    if failures:
        print(f"\n{len(failures)} checks failed:", *failures, sep="\n  ")
        return 1
    print("\nall checks passed")
    return 0


URI_REFERENCE = re.compile(r"^(?:[A-Za-z0-9\-._~/!$&'()*+,;=:@]|%[0-9A-Fa-f]{2})+$")


def validate_sarif(doc, version):
    """The parts of the SARIF 2.1.0 schema that tx0 writes, and that they agree."""
    expect(doc.get("version") == "2.1.0", "version")
    expect(doc.get("$schema", "").endswith("sarif-2.1.0.json"), "$schema")
    expect(isinstance(doc.get("runs"), list) and len(doc["runs"]) == 1, "one run")
    run_ = doc["runs"][0]
    driver = run_["tool"]["driver"]
    expect(driver["name"] == "tx0" and driver.get("version") == version, f"driver {driver.get('version')}")
    rules = driver.get("rules", [])
    ids = [rule["id"] for rule in rules]
    expect(len(set(ids)) == len(ids), "rule ids repeat")
    for rule in rules:
        expect(rule.get("shortDescription", {}).get("text"), f"{rule['id']} has no short description")
        level = rule.get("defaultConfiguration", {}).get("level", "warning")
        expect(level in {"none", "note", "warning", "error"}, f"{rule['id']} level {level}")
    expect(run_.get("columnKind") in {None, "utf16CodeUnits", "unicodeCodePoints"}, "columnKind")
    seen = set()
    for result in run_["results"]:
        rule = result["ruleId"]
        expect(rule in ids, f"{rule} is not among the rules")
        if "ruleIndex" in result:
            expect(ids[result["ruleIndex"]] == rule, f"ruleIndex of {rule}")
        expect(result.get("level", "warning") in {"none", "note", "warning", "error"}, "level")
        expect(result["message"]["text"], "empty message")
        expect(result.get("partialFingerprints"), "no fingerprints")
        locations = result["locations"]
        expect(len(locations) >= 1, "no location")
        physical = locations[0]["physicalLocation"]
        uri = physical["artifactLocation"]["uri"]
        expect(URI_REFERENCE.match(uri) and not uri.startswith("/"), f"{uri!r} is not a relative URI reference")
        region = physical["region"]
        expect(region["startLine"] >= 1 and region.get("startColumn", 1) >= 1, f"region {region}")
        expect(region.get("endLine", region["startLine"]) >= region["startLine"], f"region {region}")
        for fix in result.get("fixes", []):
            for change in fix["artifactChanges"]:
                expect(change["artifactLocation"]["uri"] == uri, "fix names another file")
                expect(change["replacements"], "fix without replacements")
        seen.add((rule, urllib.parse.unquote(uri), region["startLine"]))
    expect(seen == EXPECTED, f"results {sorted(seen)}")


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
            message = self.messages.get(timeout=left)
            expect(message is not None, f"the server ended: {self.stderr()}")
            if test(message):
                return message
            self.pending.append(message)

    def reply(self, id, timeout=30):
        return self._next(lambda m: m.get("id") == id and "method" not in m, timeout)

    def notification(self, method, test, timeout=30):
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


def installer(ctx):
    """The installer of this system, from a local HTTPS server that serves the archive the
    way the GitHub release does, under <base>/<tag>/; and a mirror with a wrong sum."""
    www = ctx.tmp / "www"
    for mirror in ["good", "bad"]:
        (www / mirror / ctx.tag).mkdir(parents=True)
        shutil.copy(ctx.archive, www / mirror / ctx.tag)
        shutil.copy(str(ctx.archive) + ".sha256", www / mirror / ctx.tag)
    sum_file = www / "bad" / ctx.tag / (ctx.archive.name + ".sha256")
    sum_file.write_text("0" * 64 + "  " + ctx.archive.name + "\n")

    cert = None

    @check("a certificate for the local HTTPS server")
    def _():
        nonlocal cert
        cert = certificate(ctx.tmp / "tls")
        if WINDOWS:
            code, out, err = run(["pwsh", "-NoProfile", "-Command",
                                  f"Import-Certificate -FilePath '{cert[0]}' -CertStoreLocation Cert:\\LocalMachine\\Root"])
            expect(code == 0, f"import: {out} {err}")

    if cert is None:
        return
    server = https_server(www, *cert)
    base = f"https://127.0.0.1:{server.server_address[1]}"
    try:
        shells = [["pwsh", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"],
                  ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]] if WINDOWS else [["sh"]]
        script = ROOT / "packaging" / "install" / ("install.ps1" if WINDOWS else "install.sh")
        for shell in shells:
            label = shell[0]

            @check(f"the installer ({label}) installs the archive from a mirror")
            def _():
                dest = ctx.tmp / f"installed-{label}"
                env = dict(ctx.env, TX0_DOWNLOAD_BASE=f"{base}/good", TX0_VERSION=ctx.version,
                           TX0_INSTALL_DIR=str(dest), CURL_CA_BUNDLE=str(cert[0]))
                code, out, err = run([*shell, script], env=env, cwd=ctx.tmp)
                expect(code == 0, f"exit {code}: {out} {err}")
                code, out, err = run([dest / EXE, "--version"])
                expect(out == f"tx0 {ctx.version}\n", f"installed: {code} {out!r} {err!r}")
                expect(sha256(dest / EXE) == sha256(ctx.binary), "the installed binary differs")

            @check(f"the installer ({label}) refuses an archive whose sum does not match")
            def _():
                dest = ctx.tmp / f"refused-{label}"
                env = dict(ctx.env, TX0_DOWNLOAD_BASE=f"{base}/bad", TX0_VERSION=ctx.version,
                           TX0_INSTALL_DIR=str(dest), CURL_CA_BUNDLE=str(cert[0]))
                code, out, err = run([*shell, script], env=env, cwd=ctx.tmp)
                expect(code != 0 and "does not match" in out + err, f"exit {code}: {out} {err}")
                expect(not (dest / EXE).exists(), "installed anyway")
    finally:
        server.shutdown()


def certificate(directory):
    """A self-signed certificate for 127.0.0.1, made with the openssl command."""
    directory.mkdir()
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


def https_server(directory, cert, key):
    handler = lambda *a, **k: Quiet(*a, directory=str(directory), **k)  # noqa: E731
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format, *args):
        pass


def wheel(ctx):
    out = ctx.out / "wheel"

    @check("the wheel installs with pip and runs")
    def _():
        code, stdout, err = run([sys.executable, ROOT / "packaging" / "wheel.py", ctx.binary, ctx.version,
                                 ctx.target, out])
        expect(code == 0, f"wheel.py: {stdout} {err}")
        built = Path(stdout.strip())
        with zipfile.ZipFile(built) as z:
            expect(z.testzip() is None, "a damaged member")
        venv = ctx.tmp / "venv"
        code, stdout, err = run([sys.executable, "-m", "venv", venv])
        expect(code == 0, f"venv: {err}")
        bin_dir = venv / ("Scripts" if WINDOWS else "bin")
        python = bin_dir / ("python.exe" if WINDOWS else "python")
        code, stdout, err = run([python, "-m", "pip", "install", "--no-index", "--disable-pip-version-check",
                                 built], timeout=300)
        expect(code == 0, f"pip: {stdout} {err}")
        code, stdout, err = run([bin_dir / EXE, "--version"])
        expect(stdout == f"tx0 {ctx.version}\n", f"{code} {stdout!r} {err!r}")


def npm(ctx):
    out = ctx.out / "npm"
    npm_command = shutil.which("npm")

    @check("the npm packages install and npx runs tx0")
    def _():
        expect(npm_command, "no npm command")
        layout = ctx.tmp / "npm-platform"
        code, stdout, err = run([sys.executable, ROOT / "packaging" / "npm.py", "platform", ctx.version, ctx.target,
                                 ctx.binary, layout])
        expect(code == 0, f"npm.py: {stdout} {err}")
        out.mkdir(parents=True, exist_ok=True)
        code, stdout, err = run([npm_command, "pack", layout, "--pack-destination", out], cwd=ctx.tmp, timeout=300)
        expect(code == 0, f"npm pack: {stdout} {err}")
        platform = [p for p in out.iterdir() if p.suffix == ".tgz"]
        main = list(ctx.npm_main.glob("*.tgz"))
        expect(len(platform) == 1 and len(main) == 1, f"tarballs {platform} {main}")
        consumer = ctx.tmp / "npm-consumer"
        consumer.mkdir()
        (consumer / "package.json").write_text('{"name": "consumer", "version": "1.0.0", "private": true}\n')
        # The other platform packages of this version are not on the registry yet; they are
        # optional, so npm leaves them out.
        code, stdout, err = run([npm_command, "install", "--no-audit", "--no-fund", platform[0], main[0]],
                                cwd=consumer, timeout=600)
        expect(code == 0, f"npm install: {stdout} {err}")
        code, stdout, err = run([npm_command, "exec", "--no", "--", "tx0", "--version"], cwd=consumer)
        expect(stdout.strip() == f"tx0 {ctx.version}", f"npx: {code} {stdout!r} {err!r}")
        code, _, err = run(["node", consumer / "node_modules" / "@tx0" / "cli" / "bin" / "tx0.js", "check",
                            ctx.project("npm-check")], env=ctx.env)
        expect(code == 1, f"the launcher passes the exit code on: {code} {err}")


def docker(ctx):
    arch = {"x86_64": "amd64", "aarch64": "arm64"}[ctx.target.split("-")[0]]

    @check("the container image builds and checks a mounted project")
    def _():
        context = ctx.tmp / "docker"
        (context / arch).mkdir(parents=True)
        shutil.copy(ctx.binary, context / arch / "tx0")
        for name in ["LICENSE-MIT", "LICENSE-APACHE", "THIRD_PARTY.md"]:
            shutil.copy(ROOT / name, context)
        tag = "tx0-e2e:" + ctx.version
        # TARGETARCH is set by BuildKit; the classic builder needs it given.
        code, out, err = run(["docker", "build", "--platform", f"linux/{arch}", "--build-arg",
                              f"VERSION={ctx.version}", "--build-arg", f"TARGETARCH={arch}", "-f", ROOT / "packaging" / "docker" / "Dockerfile", "-t", tag,
                              context], timeout=600)
        expect(code == 0, f"docker build: {out} {err}")
        code, out, err = run(["docker", "run", "--rm", tag, "--version"])
        expect(out == f"tx0 {ctx.version}\n", f"{code} {out!r} {err!r}")
        mounted = ctx.project("docker-project")
        before = sorted(str(p.relative_to(mounted)) for p in mounted.rglob("*"))
        code, out, err = run(["docker", "run", "--rm", "-v", f"{mounted}:/src", tag, "check", "--format", "json"])
        expect(code == 1 and findings_of(out)[1] == EXPECTED, f"exit {code}: {out[:500]} {err}")
        after = sorted(str(p.relative_to(mounted)) for p in mounted.rglob("*"))
        expect(before == after, f"the container wrote into the project: {set(after) - set(before)}")


if __name__ == "__main__":
    sys.exit(main())
