"""Tests the release archives of tx0 end to end, on the system they were built for, before
anything is published.

usage: python packaging/e2e/e2e.py --version VERSION --target TARGET --dist DIR
           --npm-main DIR --out DIR [--old-version VERSION] [--docker] [--no-real-trees]
           [--only CHANNELS]

Everything runs from the archives in DIR, never from a build tree. Each archive is checked
against its .sha256 and unpacked, and the binary is run on a small project with known
findings in several languages (every output format, SARIF checked against the structure
SARIF 2.1.0 prescribes). Then every way to install tx0 goes through its whole life:

  script   install.sh (in sh, bash and the other shells of the system, and piped as
           `curl | sh` runs it) or install.ps1 (PowerShell 7, Windows PowerShell, and as
           `irm | iex` runs it), from a local HTTPS mirror laid out like tx0.io/download;
           a damaged archive is refused and leaves the installed binary alone
  archive  the archive unpacked by hand
  npm      @tx0/cli and its platform package from a local npm registry, installed with
           `npm install -g` into a prefix of its own, and run with npx
  pip      the wheel from a local package index, installed into a fresh virtual environment
  docker   the container image, built for this machine (with --docker)

For each: install the older version (--old-version, an archive in DIR as well) and use it,
update through the same channel, use the new version on the cache the old one left (check,
the hook of a coding agent, fix, the language and tool servers, watch, ui, setup, doctor),
uninstall as documented, and find nothing left behind but the documented cache and
configuration. The wheel and the npm platform package are left in OUT/wheel and OUT/npm for
the release. Real projects at fixed tags are checked with all rules unless --no-real-trees.

Only the standard library is used. Failures are collected and listed at the end.
"""

import argparse
import os
import re
import shutil
import sys
import tarfile
import tempfile
import urllib.parse
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from suite import (  # noqa: E402
    EXE, EXPECTED, MACOS, ROOT, WINDOWS, Sandbox, Session, Tx0, certificate, check, docker_suite,
    expect, failures, findings_of, finish, leftovers, npm_registry, python_index, run, sha256, static_server,
    use_suite,
)

CHANNELS = ["formats", "script", "archive", "npm", "pip", "docker", "real"]


class Context:
    def __init__(self, args):
        self.version = args.version
        self.old = args.old_version
        self.target = args.target
        self.windows_target = "windows" in args.target
        self.dist = Path(args.dist).resolve()
        self.npm_main = Path(args.npm_main).resolve()
        self.out = Path(args.out).resolve()
        self.tmp = Path(tempfile.mkdtemp(prefix="tx0-e2e-")).resolve()
        self.binaries = {}
        self.docker = args.docker

    def name(self, version):
        return f"tx0-v{version}-{self.target}"

    def archive(self, version):
        return self.dist / (self.name(version) + (".zip" if self.windows_target else ".tar.gz"))

    def versions(self):
        return [v for v in (self.old, self.version) if v]

    def unpack(self, version, dest):
        archive = self.archive(version)
        if self.windows_target:
            with zipfile.ZipFile(archive) as z:
                z.extractall(dest)
        else:
            with tarfile.open(archive) as t:
                t.extractall(dest, filter="data")
        return dest / self.name(version)

    @property
    def binary(self):
        return self.binaries[self.version]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--old-version")
    parser.add_argument("--target", required=True)
    parser.add_argument("--dist", required=True)
    parser.add_argument("--npm-main", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--docker", action="store_true")
    parser.add_argument("--no-real-trees", action="store_true")
    parser.add_argument("--only", help="a comma-separated list of: " + ", ".join(CHANNELS))
    args = parser.parse_args()
    ctx = Context(args)
    only = set(args.only.split(",")) if args.only else set(CHANNELS)
    if not args.docker:
        only.discard("docker")
    if args.no_real_trees:
        only.discard("real")
    print(f"testing {', '.join(map(str, map(ctx.archive, ctx.versions())))} in {ctx.tmp}", flush=True)

    for version in ctx.versions():
        @check(f"the archive of {version} matches its SHA-256 sum and unpacks")
        def _(version=version):
            archive = ctx.archive(version)
            line = Path(str(archive) + ".sha256").read_text().split()
            expect(line[0] == sha256(archive), "the sum does not match")
            expect(line[1].lstrip("*") == archive.name, f"the sum names {line[1]}")
            unpacked = ctx.unpack(version, ctx.tmp / "unpacked")
            names = sorted(p.name for p in unpacked.iterdir())
            # The older version may be an earlier release, packed before THIRD_PARTY.md was added.
            if version == ctx.version:
                expect(names == sorted([EXE, "LICENSE-APACHE", "LICENSE-MIT", "README.md", "THIRD_PARTY.md"]),
                       f"contents: {names}")
            expect(EXE in names, f"contents: {names}")
            expect(WINDOWS or os.access(unpacked / EXE, os.X_OK), "the binary is not executable")
            ctx.binaries[version] = unpacked / EXE

    if failures:
        return finish(ctx.tmp)

    if "formats" in only:
        formats(ctx)
    if "script" in only:
        script(ctx)
    if "archive" in only:
        by_hand(ctx)
    if "npm" in only:
        npm(ctx)
    if "pip" in only:
        pip(ctx)
    if "docker" in only:
        docker(ctx)
    if "real" in only:
        real_trees(ctx)
    return finish(ctx.tmp)


def formats(ctx):
    sb = Sandbox(ctx.tmp, "formats")
    t = Tx0("archive", [ctx.binary], sb, ctx.version)
    project = sb.project("project")

    @check("tx0 check reports the known findings in its own format")
    def _():
        code, out, err = t(["check"], cwd=project)
        expect(code == 1, f"exit {code}: {err}")
        for rule, path, line in EXPECTED:
            expect(f"[{rule}]" in out and f"--> {path}:{line}:" in out, f"missing {rule} at {path}:{line}\n{out}")
        expect(f"{len(EXPECTED)} findings in 6 files; 6 files checked" in out, out[-300:])

    @check("tx0 check --format json is complete and stable")
    def _():
        code, first, err = t(["check", "--format", "json"], cwd=project)
        expect(code == 1, f"exit {code}: {err}")
        found, keys = findings_of(first)
        expect(keys == EXPECTED, f"found {sorted(keys)}")
        expect(len({f["id"] for f in found}) == len(found), "ids repeat")
        expect(len({f["identity"] for f in found}) == len(found), "identities repeat")
        code, second, _ = t(["check", "--format", "json"], cwd=project)
        expect(second == first, "a second run differs from the first")

    @check("tx0 check --format agent")
    def _():
        code, out, err = t(["check", "--format", "agent"], cwd=project)
        expect(code == 1, f"exit {code}: {err}")
        expect(out.startswith(f"tx0: {len(EXPECTED)} findings"), out[:200])

    @check("tx0 check --format sarif is valid SARIF 2.1.0")
    def _():
        import json
        code, out, err = t(["check", "--format", "sarif"], cwd=project)
        expect(code == 1, f"exit {code}: {err}")
        validate_sarif(json.loads(out), ctx.version)


def old_then_new(t_old, project):
    """The older version checks a project and fills the cache. Returns a check for after the
    update: on that cache, the new version must report what it reports with an empty one."""
    code, out, err = t_old(["--version"])
    expect(code == 0 and out == f"tx0 {t_old.version}\n", f"old: {code} {out!r} {err!r}")
    (project / "tx0.toml").unlink()
    code, out, err = t_old(["check", "--format", "json"], cwd=project)
    expect(code in (0, 1) and out.strip(), f"old check: exit {code}: {err[-1000:]}")


def cache_carried(label, t, project):
    """After an update, the cache the old version left is read or replaced, never trusted
    blindly: the findings are those of a run with an empty cache."""
    @check(f"{label}: the new version reports the same on the old version's cache as on an empty one")
    def _():
        expect(project.exists(), "the old version did not run")
        code, out, err = t(["check", "--format", "json"], cwd=project)
        expect(code in (0, 1), f"exit {code}: {err[-1000:]}")
        fresh = t.sandbox.root / "fresh-cache"
        code2, out2, err2 = t(["check", "--format", "json"], cwd=project, TX0_CACHE=str(fresh))
        expect(code2 == code and findings_of(out2)[1] == findings_of(out)[1],
               f"with the old cache: {sorted(findings_of(out)[1])}, with none: {sorted(findings_of(out2)[1])}")


def script(ctx):
    """install.sh or install.ps1 from a local HTTPS mirror laid out like tx0.io/download:
    <base>/latest names the latest version, the files are in <base>/<version>/."""
    www = ctx.tmp / "www"
    for mirror in ["good", "bad"]:
        for version in ctx.versions():
            (www / mirror / version).mkdir(parents=True)
            shutil.copy(ctx.archive(version), www / mirror / version)
            shutil.copy(str(ctx.archive(version)) + ".sha256", www / mirror / version)
        (www / mirror / "latest").write_text(ctx.version + "\n")
    archive = ctx.archive(ctx.version)
    (www / "bad" / ctx.version / (archive.name + ".sha256")).write_text("0" * 64 + "  " + archive.name + "\n")

    tls = None

    @check("a certificate for the local HTTPS mirror")
    def _():
        nonlocal tls
        tls = certificate(ctx.tmp / "tls")
        if WINDOWS:
            code, out, err = run(["pwsh", "-NoProfile", "-Command",
                                  f"Import-Certificate -FilePath '{tls[0]}' -CertStoreLocation Cert:\\LocalMachine\\Root"])
            expect(code == 0, f"import: {out} {err}")

    if tls is None:
        return
    server, base = static_server(www, tls)
    path = ROOT / "packaging" / "install" / ("install.ps1" if WINDOWS else "install.sh")
    text = path.read_bytes()
    if WINDOWS:
        piped = f"& {{ Get-Content -Raw '{path}' | Invoke-Expression }}"
        shells = [("irm-iex", ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", piped], None),
                  ("pwsh", ["pwsh", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path], None),
                  ("powershell", ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path], None)]
    else:
        # As `curl -LsSf https://tx0.io/install.sh | sh` runs it: the script on standard input.
        shells = [("curl-sh", ["sh"], text), ("sh", ["sh", path], None), ("bash", ["bash", path], None)]
        for extra in (["zsh"] if MACOS else ["dash", "busybox"]):
            if shutil.which(extra):
                shells.append((extra, [extra, "sh", path] if extra == "busybox" else [extra, path], None))
    try:
        for i, (label, command, stdin) in enumerate(shells):
            script_lifecycle(ctx, f"script ({label})", command, stdin, base, tls[0], full=i == 0)
        if ctx.docker and not WINDOWS:
            # Small images have neither bash nor curl: BusyBox sh and wget only.
            @check("script (alpine): installs with BusyBox sh and wget")
            def _():
                code, out, err = run(["docker", "run", "--rm", "-i", "--network", "host", "-v", f"{tls[0]}:/cert.pem:ro",
                                      "-e", f"TX0_DOWNLOAD_BASE={base}/good", "-e", "SSL_CERT_FILE=/cert.pem",
                                      "alpine:3", "sh", "-c", "sh && ~/.local/bin/tx0 --version"],
                                     input=text, timeout=600)
                expect(code == 0 and out.endswith(f"tx0 {ctx.version}\n"), f"exit {code}: {out} {err[-2000:]}")
    finally:
        server.shutdown()


def script_lifecycle(ctx, label, command, stdin, base, cert, full):
    sb = Sandbox(ctx.tmp, label.replace(" ", "-").replace("(", "").replace(")", ""))
    sb.mark()
    dest = sb.home / ".local" / "bin"
    installed = dest / EXE
    state = {}

    def install(mirror="good", version=None, on_path=False):
        env = dict(sb.env, TX0_DOWNLOAD_BASE=f"{base}/{mirror}", CURL_CA_BUNDLE=str(cert), SSL_CERT_FILE=str(cert))
        if version:
            env["TX0_VERSION"] = version
        if on_path:
            env["PATH"] = str(dest) + os.pathsep + env["PATH"]
        return run(command, cwd=sb.root, env=env, input=stdin, timeout=300)

    if ctx.old:
        @check(f"{label}: installs {ctx.old} into ~/.local/bin and runs it")
        def _():
            code, out, err = install(version=ctx.old)
            expect(code == 0, f"exit {code}: {out} {err}")
            old_then_new(Tx0(label, [installed], sb, ctx.old), sb.project("old"))

    @check(f"{label}: installs the latest version {ctx.version} over the old one, says how to put it on PATH")
    def _():
        code, out, err = install()
        expect(code == 0, f"exit {code}: {out} {err}")
        expect(sha256(installed) == sha256(ctx.binary), "the installed binary is not the one of the archive")
        expect(f"installed tx0 {ctx.version} to " in out + err, out + err)
        expect("is not on your PATH" in err and f'export PATH="{dest}:$PATH"' in err if not WINDOWS
               else "is not on your PATH" in out + err, f"no PATH hint: {out} {err}")
        state["log"] = out + err

    @check(f"{label}: run again with tx0 on PATH, installs in place and gives no PATH hint")
    def _():
        code, out, err = install(on_path=True)
        expect(code == 0 and "is not on your PATH" not in out + err, f"exit {code}: {out} {err}")
        expect(sha256(installed) == sha256(ctx.binary), "the binary changed")
        expect(sorted(p.name for p in dest.iterdir()) == [EXE], f"in {dest}: {list(dest.iterdir())}")

    @check(f"{label}: refuses an archive whose sum does not match and keeps the installed binary")
    def _():
        before = sha256(installed)
        code, out, err = install(mirror="bad", version=ctx.version)
        expect(code != 0 and "does not match" in out + err, f"exit {code}: {out} {err}")
        expect(sha256(installed) == before, "the installed binary changed")

    if not full:
        @check(f"{label}: the installed tx0 runs")
        def _():
            code, out, _ = run([installed, "--version"], env=sb.env)
            expect(out == f"tx0 {ctx.version}\n", f"{code} {out!r}")
        return

    t = Tx0(label, [installed], sb, ctx.version, bin_dir=dest)
    if ctx.old:
        cache_carried(label, t, sb.root / "old")
    use_suite(t)

    @check(f"{label}: the uninstall the installer printed removes tx0, and the cache is where it said")
    def _():
        log = state.get("log", "")
        line = next((l for l in log.splitlines() if "to uninstall:" in l), None)
        expect(line, f"no uninstall line: {log}")
        if WINDOWS:
            target = line.split("Remove-Item '", 1)[1].split("'", 1)[0]
        else:
            target = line.split('rm "', 1)[1].split('"', 1)[0]
        expect(Path(target) == installed, f"the line names {target}")
        cache = line.rsplit("the cache is in ", 1)[1].strip()
        expect(Path(cache) == sb.cache(), f"the line names the cache {cache}, tx0 uses {sb.cache()}")
        Path(target).unlink()

    leftovers(label, sb, [installed])


def by_hand(ctx):
    """The archive unpacked by hand into a directory on PATH, then replaced by the new one."""
    label = "archive"
    sb = Sandbox(ctx.tmp, label)
    sb.mark()
    bin_dir = sb.root / "opt" / "bin"
    installed = bin_dir / EXE

    def put(version):
        unpacked = ctx.unpack(version, sb.root / f"unpacked-{version}")
        bin_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy(unpacked / EXE, installed)

    if ctx.old:
        @check(f"{label}: {ctx.old} unpacked by hand runs")
        def _():
            put(ctx.old)
            old_then_new(Tx0(label, [installed], sb, ctx.old), sb.project("old"))

    @check(f"{label}: {ctx.version} unpacked over it")
    def _():
        put(ctx.version)
        expect(sha256(installed) == sha256(ctx.binary), "not the new binary")

    t = Tx0(label, [installed], sb, ctx.version, bin_dir=bin_dir)
    if ctx.old:
        cache_carried(label, t, sb.root / "old")
    use_suite(t)

    @check(f"{label}: uninstall by deleting the binary")
    def _():
        installed.unlink()

    leftovers(label, sb, [installed])


def npm(ctx):
    label = "npm"
    npm_command = shutil.which("npm")
    out = ctx.out / "npm"
    tarballs = []

    @check("npm: the packages of each version pack")
    def _():
        expect(npm_command, "no npm command")
        out.mkdir(parents=True, exist_ok=True)
        for version in ctx.versions():
            layout = ctx.tmp / f"npm-platform-{version}"
            code, stdout, err = run([sys.executable, ROOT / "packaging" / "npm.py", "platform", version, ctx.target,
                                     ctx.binaries[version], layout])
            expect(code == 0, f"npm.py: {stdout} {err}")
            dest = out if version == ctx.version else ctx.tmp / "npm-old"
            dest.mkdir(parents=True, exist_ok=True)
            code, stdout, err = run([npm_command, "pack", layout, "--pack-destination", dest], cwd=ctx.tmp,
                                    timeout=300)
            expect(code == 0, f"npm pack: {stdout} {err}")
            tarballs.extend(dest.glob(f"*-{version}.tgz"))
            mains = list(ctx.npm_main.glob(f"*-{version}.tgz"))
            if not mains:
                main_layout = ctx.tmp / f"npm-main-{version}"
                code, stdout, err = run([sys.executable, ROOT / "packaging" / "npm.py", "main", version, main_layout])
                expect(code == 0, f"npm.py: {stdout} {err}")
                main_dest = ctx.tmp / f"npm-main-{version}.packed"
                main_dest.mkdir()
                code, stdout, err = run([npm_command, "pack", main_layout, "--pack-destination", main_dest],
                                        cwd=ctx.tmp, timeout=300)
                expect(code == 0, f"npm pack: {stdout} {err}")
                mains = list(main_dest.glob("*.tgz"))
            expect(len(mains) == 1, f"the main package of {version}: {mains}")
            tarballs.extend(mains)
        expect(len(tarballs) == 2 * len(ctx.versions()), f"tarballs: {tarballs}")

    if len(tarballs) != 2 * len(ctx.versions()):
        return
    server, registry = npm_registry(tarballs, ctx.version)
    sb = Sandbox(ctx.tmp, label)
    sb.mark()
    prefix = sb.root / "npm-prefix"
    sb.env.update(npm_config_prefix=str(prefix), npm_config_registry=registry + "/")
    bin_dir = prefix if WINDOWS else prefix / "bin"
    command = bin_dir / ("tx0.cmd" if WINDOWS else "tx0")

    def npm_(*args, cwd=None):
        return run([npm_command, *args], cwd=cwd or sb.root, env=sb.env, timeout=600)

    try:
        if ctx.old:
            @check(f"npm: npm install -g @tx0/cli@{ctx.old} installs and runs")
            def _():
                code, stdout, err = npm_("install", "-g", f"@tx0/cli@{ctx.old}")
                expect(code == 0, f"exit {code}: {stdout} {err}")
                old_then_new(Tx0(label, [command], sb, ctx.old), sb.project("old"))

        @check(f"npm: {'npm update -g' if ctx.old else 'npm install -g'} brings @tx0/cli {ctx.version}")
        def _():
            args = ("update", "-g", "@tx0/cli") if ctx.old else ("install", "-g", "@tx0/cli")
            code, stdout, err = npm_(*args)
            expect(code == 0, f"exit {code}: {stdout} {err}")
            code, stdout, err = run([command, "--version"], env=sb.env)
            expect(stdout == f"tx0 {ctx.version}\n", f"after the update: {code} {stdout!r} {err!r}")

        @check("npm: npx @tx0/cli check runs without an install")
        def _():
            project = sb.project("npx")
            env = {k: v for k, v in sb.env.items() if k != "npm_config_prefix"}
            code, stdout, err = run([npm_command, "exec", "--yes", f"--package=@tx0/cli@{ctx.version}", "--",
                                     "tx0", "check"], cwd=project, env=env, timeout=600)
            expect(code == 1 and f"{len(EXPECTED)} findings" in stdout, f"exit {code}: {stdout[-500:]} {err[-1000:]}")

        t = Tx0(label, [command], sb, ctx.version, bin_dir=bin_dir)
        if ctx.old:
            cache_carried(label, t, sb.root / "old")
        use_suite(t)

        @check("npm: npm uninstall -g @tx0/cli removes the command and the packages")
        def _():
            code, stdout, err = npm_("uninstall", "-g", "@tx0/cli")
            expect(code == 0, f"exit {code}: {stdout} {err}")
            rest = [str(p.relative_to(prefix)) for p in prefix.rglob("*") if "tx0" in str(p) and not p.is_dir()]
            expect(not rest, f"left in the prefix: {rest}")
            shutil.rmtree(prefix)
    finally:
        server.shutdown()
    leftovers(label, sb, [command])


def pip(ctx):
    label = "pip"
    out = ctx.out / "wheel"
    wheels = []

    @check("pip: the wheel of each version builds")
    def _():
        for version in ctx.versions():
            dest = out if version == ctx.version else ctx.tmp / "wheel-old"
            code, stdout, err = run([sys.executable, ROOT / "packaging" / "wheel.py", ctx.binaries[version], version,
                                     ctx.target, dest])
            expect(code == 0, f"wheel.py: {stdout} {err}")
            built = Path(stdout.strip())
            with zipfile.ZipFile(built) as z:
                expect(z.testzip() is None, "a damaged member")
            wheels.append(built)

    if len(wheels) != len(ctx.versions()):
        return
    server, index = python_index(wheels)
    sb = Sandbox(ctx.tmp, label)
    venv = sb.root / "venv"
    bin_dir = venv / ("Scripts" if WINDOWS else "bin")
    python = bin_dir / ("python.exe" if WINDOWS else "python")
    command = bin_dir / EXE
    pep440 = {v: run([sys.executable, ROOT / "packaging" / "wheel.py", "--pep440", v])[1].strip()
              for v in ctx.versions()}

    def pip_(*args):
        return run([python, "-m", "pip", *args, "--index-url", f"{index}/simple/", "--trusted-host", "127.0.0.1"],
                   env=sb.env, timeout=600)

    try:
        @check("pip: a fresh virtual environment")
        def _():
            code, stdout, err = run([sys.executable, "-m", "venv", venv], env=sb.env)
            expect(code == 0, f"venv: {stdout} {err}")
            # What Python itself writes into the home is not tx0's.
            sb.mark()

        if ctx.old:
            @check(f"pip: pip install tx0=={pep440[ctx.old]} installs and runs")
            def _():
                code, stdout, err = pip_("install", f"tx0=={pep440[ctx.old]}")
                expect(code == 0, f"exit {code}: {stdout} {err}")
                old_then_new(Tx0(label, [command], sb, ctx.old), sb.project("old"))

        @check(f"pip: pip install -U tx0 brings {pep440[ctx.version]}")
        def _():
            pre = ["--pre"] if "-" in ctx.version else []
            code, stdout, err = pip_("install", "-U", *pre, "tx0")
            expect(code == 0, f"exit {code}: {stdout} {err}")
            code, stdout, err = run([command, "--version"], env=sb.env)
            expect(stdout == f"tx0 {ctx.version}\n", f"after the update: {code} {stdout!r} {err!r}")

        t = Tx0(label, [command], sb, ctx.version, bin_dir=bin_dir)
        if ctx.old:
            cache_carried(label, t, sb.root / "old")
        use_suite(t)

        @check("pip: pip uninstall tx0 removes the command")
        def _():
            code, stdout, err = run([python, "-m", "pip", "uninstall", "-y", "tx0"], env=sb.env, timeout=300)
            expect(code == 0, f"exit {code}: {stdout} {err}")
            expect(not command.exists(), "the command is still there")
            shutil.rmtree(venv)
    finally:
        server.shutdown()
    leftovers(label, sb, [command])


def docker(ctx):
    arch = {"x86_64": "amd64", "aarch64": "arm64"}[ctx.target.split("-")[0]]
    sb = Sandbox(ctx.tmp, "docker")
    tags = {}
    for version in ctx.versions():
        @check(f"docker: the image of {version} builds as the release builds it")
        def _(version=version):
            context = ctx.tmp / f"docker-{version}"
            (context / arch).mkdir(parents=True)
            shutil.copy(ctx.binaries[version], context / arch / "tx0")
            for name in ["LICENSE-MIT", "LICENSE-APACHE", "THIRD_PARTY.md"]:
                shutil.copy(ROOT / name, context)
            tag = f"tx0-e2e:{version}"
            # TARGETARCH is set by BuildKit; the classic builder needs it given.
            code, out, err = run(["docker", "build", "--platform", f"linux/{arch}", "--build-arg",
                                  f"VERSION={version}", "--build-arg", f"TARGETARCH={arch}", "-f",
                                  ROOT / "packaging" / "docker" / "Dockerfile", "-t", tag, context], timeout=600)
            expect(code == 0, f"docker build: {out} {err}")
            tags[version] = tag

    if ctx.old in tags:
        @check(f"docker: the image of {ctx.old} runs")
        def _():
            code, out, err = run(["docker", "run", "--rm", tags[ctx.old], "--version"], timeout=300)
            expect(out == f"tx0 {ctx.old}\n", f"{code} {out!r} {err!r}")
    if ctx.version in tags:
        docker_suite("docker", tags[ctx.version], sb, ctx.version)

    @check("docker: docker rmi removes the images")
    def _():
        for tag in tags.values():
            code, out, err = run(["docker", "rmi", "--force", tag], timeout=300)
            expect(code == 0, f"rmi {tag}: {out} {err}")
            code, _, _ = run(["docker", "image", "inspect", tag])
            expect(code != 0, f"{tag} is still there")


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
    sb = Sandbox(ctx.tmp, "real")
    for name, url, tag, sources in REAL_TREES:
        @check(f"tx0 check --tier all, tx0 hook and tx0 mcp on {name} {tag}")
        def _(name=name, url=url, tag=tag, sources=sources):
            tree = sb.root / name
            code, _, err = run(["git", "-c", "core.longpaths=true", "clone", "--quiet", "--depth", "1", "--branch", tag, url, tree], timeout=300)
            expect(code == 0, f"git clone: {err}")
            env = dict(sb.env, TX0_CACHE=str(sb.root / f"{name}-cache"))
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



if __name__ == "__main__":
    sys.exit(main())
