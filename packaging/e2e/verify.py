"""Tests a published release of tx0 from the channels people install it from, with nothing
built locally.

usage: python packaging/e2e/verify.py --version VERSION [--previous VERSION|none]
           [--only CHANNELS] [--docker] [--cargo]
       python packaging/e2e/verify.py --print-previous VERSION
           prints the newest GitHub release before VERSION, or nothing

Channels (--only takes a comma-separated list of them):

  script   `curl -LsSf https://tx0.io/install.sh | sh`, on Windows
           `powershell -c "irm https://tx0.io/install.ps1 | iex"`
  archive  the archive of this system from the GitHub release, checked against its .sha256
           file and the release's SHA256SUMS
  npm      `npm install -g @tx0/cli` from the npm registry, into a prefix of its own
  pip      `pip install tx0` from PyPI, into a fresh virtual environment
  docker   `docker run ghcr.io/tx0io/tx0:VERSION` (with --docker)
  cargo    `cargo install --git https://github.com/tx0io/tx0 --tag vVERSION tx0` (with --cargo)

For each: install the previous release first where the channel has it (by default the
newest GitHub release before VERSION), update through the channel, use the new version
(check, the hook of a coding agent, fix, the language and tool servers, watch, ui, setup,
doctor), uninstall as documented, and find nothing left behind but the documented cache and
configuration. Registries and the site can take a few minutes to show a new version; each
channel waits for it for a while and fails, saying what is missing, after that.

Only the standard library is used. Failures are collected and listed at the end.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import tarfile
import tempfile
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from suite import (  # noqa: E402
    EXE, ROOT, WINDOWS, Sandbox, Skip, Tx0, check, docker_suite, expect, finish, findings_of, leftovers, retry, run,
    use_suite,
)

REPO = "tx0io/tx0"
SITE = "https://tx0.io"
IMAGE = "ghcr.io/tx0io/tx0"
CHANNELS = ["script", "archive", "npm", "pip", "docker", "cargo"]
WAIT = 15  # minutes a channel waits for the new version to show


def target():
    import platform
    machine = platform.machine().lower()
    arch = "aarch64" if machine in ("arm64", "aarch64") else "x86_64"
    if WINDOWS:
        return f"{arch}-pc-windows-msvc"
    if sys.platform == "darwin":
        return f"{arch}-apple-darwin"
    return f"{arch}-unknown-linux-musl"


def fetch(url, binary=False):
    headers = {"User-Agent": "tx0-release-verify"}
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if token and url.startswith("https://api.github.com/"):
        headers["Authorization"] = f"Bearer {token}"
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as response:
            data = response.read()
    except (urllib.error.URLError, TimeoutError):
        return None
    return data if binary else data.decode("utf-8", "replace")


def version_key(version):
    core, _, pre = version.partition("-")
    numbers = tuple(int(n) for n in core.split("."))
    parts = tuple((0, int(p), "") if p.isdigit() else (1, 0, p) for p in pre.split(".")) if pre else ()
    return numbers, 0 if pre else 1, parts


def previous_release(version):
    """The newest version before VERSION that any channel has published: the GitHub
    releases, the npm registry and PyPI."""
    found = set()
    text = fetch(f"https://api.github.com/repos/{REPO}/releases?per_page=100")
    for release in json.loads(text) if text else []:
        if not release.get("draft"):
            found.add(release.get("tag_name", "").lstrip("v"))
    text = fetch("https://registry.npmjs.org/@tx0%2fcli")
    if text:
        found.update(json.loads(text).get("versions", {}))
    text = fetch("https://pypi.org/pypi/tx0/json")
    for pypi in json.loads(text).get("releases", {}) if text else []:
        match = re.fullmatch(r"(\d+\.\d+\.\d+)(?:(a|b|rc)(\d+))?", pypi)
        if match:
            core, kind, number = match.groups()
            found.add(core + (f"-{ {'a': 'alpha', 'b': 'beta', 'rc': 'rc'}[kind]}.{number}" if kind else ""))
    older = [v for v in found if re.fullmatch(r"\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?", v)
             and version_key(v) < version_key(version)]
    return max(older, key=version_key) if older else None


def pep440(version):
    return run([sys.executable, ROOT / "packaging" / "wheel.py", "--pep440", version])[1].strip()


class Context:
    def __init__(self, args):
        self.version = args.version.lstrip("v")
        self.tmp = Path(tempfile.mkdtemp(prefix="tx0-verify-")).resolve()
        self.target = target()
        if args.previous == "none":
            self.previous = None
        elif args.previous:
            self.previous = args.previous.lstrip("v")
        else:
            self.previous = previous_release(self.version)
        self.prerelease = "-" in self.version


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--print-previous":
        print(previous_release(sys.argv[2].lstrip("v")) or "")
        return 0
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--previous")
    parser.add_argument("--only")
    parser.add_argument("--docker", action="store_true")
    parser.add_argument("--cargo", action="store_true")
    args = parser.parse_args()
    ctx = Context(args)
    only = set(args.only.split(",")) if args.only else set(CHANNELS)
    if not args.docker:
        only.discard("docker")
    if not args.cargo:
        only.discard("cargo")
    print(f"verifying tx0 {ctx.version} for {ctx.target}; previous release: {ctx.previous or 'none'}", flush=True)
    for channel in CHANNELS:
        if channel in only:
            globals()[f"channel_{channel}"](ctx)
    return finish(ctx.tmp)


def update_from(ctx, label, install_old, sb, command):
    """Installs the previous release where the channel has it; returns the project it checked."""
    if not ctx.previous:
        return None
    project = {}

    @check(f"{label}: the previous release {ctx.previous} installs and runs")
    def _():
        if not install_old():
            raise Skip(f"{ctx.previous} is not available on this channel; the update is not tested")
        t = Tx0(label, command, sb, ctx.previous)
        code, out, err = t(["--version"])
        expect(code == 0 and out == f"tx0 {ctx.previous}\n", f"{code} {out!r} {err!r}")
        root = sb.project("old")
        (root / "tx0.toml").unlink()
        code, out, err = t(["check", "--format", "json"], cwd=root)
        expect(code in (0, 1), f"check: exit {code}: {err[-1000:]}")
        project["root"] = root

    return project.get("root")


def after_update(label, t, old_project):
    if old_project is None:
        return

    @check(f"{label}: the new version reports the same on the old version's cache as on an empty one")
    def _():
        code, out, err = t(["check", "--format", "json"], cwd=old_project)
        expect(code in (0, 1), f"exit {code}: {err[-1000:]}")
        code2, out2, _ = t(["check", "--format", "json"], cwd=old_project, TX0_CACHE=str(t.sandbox.root / "fresh"))
        expect(code2 == code and findings_of(out2)[1] == findings_of(out)[1], "the findings differ")


def channel_script(ctx):
    label = "script"
    sb = Sandbox(ctx.tmp, label)
    sb.mark()
    dest = sb.home / ".local" / "bin"
    installed = dest / EXE
    if WINDOWS:
        def install(version=None):
            env = dict(sb.env, TX0_VERSION=version) if version else sb.env
            return run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
                        f"irm {SITE}/install.ps1 | iex"], cwd=sb.root, env=env, timeout=600)
    else:
        def install(version=None):
            env = dict(sb.env, TX0_VERSION=version) if version else sb.env
            return run(["sh", "-c", f"curl -LsSf {SITE}/install.sh | sh"], cwd=sb.root, env=env, timeout=600)

    old = update_from(ctx, label, lambda: install(ctx.previous)[0] == 0, sb, [installed])
    log = {}

    @check(f"{label}: the command on the site installs {ctx.version} as the latest version")
    def _():
        def attempt():
            code, out, err = install()
            log["text"] = out + err
            if code != 0:
                print(f"     exit {code}: {(out + err)[-500:]}", flush=True)
                return False
            code, out, _ = run([installed, "--version"], env=sb.env)
            if out != f"tx0 {ctx.version}\n":
                print(f"     the site installs {out.strip()!r}; {SITE}/download/latest is not {ctx.version} yet",
                      flush=True)
                return False
            return True
        retry(f"tx0 {ctx.version} from {SITE}/install.{'ps1' if WINDOWS else 'sh'}", attempt, WAIT)

    t = Tx0(label, [installed], sb, ctx.version, bin_dir=dest)
    after_update(label, t, old)
    use_suite(t)

    @check(f"{label}: the uninstall the installer printed removes tx0")
    def _():
        line = next((l for l in log.get("text", "").splitlines() if "to uninstall:" in l), None)
        if line is None:
            # Scripts published before the line was added: the documented uninstall.
            installed.unlink()
            raise Skip("the published installer prints no uninstall line; removed the binary as documented")
        path = line.split("Remove-Item '", 1)[1].split("'", 1)[0] if WINDOWS else line.split('rm "', 1)[1].split('"', 1)[0]
        expect(Path(path) == installed, f"the line names {path}")
        Path(path).unlink()

    leftovers(label, sb, [installed])


def channel_archive(ctx):
    label = "archive"
    sb = Sandbox(ctx.tmp, label)
    sb.mark()
    bin_dir = sb.root / "opt" / "bin"
    installed = bin_dir / EXE
    windows = "windows" in ctx.target

    def put(version):
        name = f"tx0-v{version}-{ctx.target}"
        archive = name + (".zip" if windows else ".tar.gz")
        base = f"https://github.com/{REPO}/releases/download/v{version}"
        data = fetch(f"{base}/{archive}", binary=True)
        sums = fetch(f"{base}/{archive}.sha256")
        if data is None or sums is None:
            return False
        digest = hashlib.sha256(data).hexdigest()
        expect(sums.split()[0] == digest, f"{archive} does not match its .sha256")
        listing = fetch(f"{base}/SHA256SUMS")
        if listing is not None:
            expect(f"{digest}  {archive}" in listing, f"{archive} is not in SHA256SUMS with this sum")
        where = sb.root / f"download-{version}"
        where.mkdir(exist_ok=True)
        (where / archive).write_bytes(data)
        if windows:
            with zipfile.ZipFile(where / archive) as z:
                z.extractall(where)
        else:
            with tarfile.open(where / archive) as t:
                t.extractall(where, filter="data")
        bin_dir.mkdir(parents=True, exist_ok=True)
        shutil.copy(where / name / EXE, installed)
        return True

    old = update_from(ctx, label, lambda: put(ctx.previous), sb, [installed])

    @check(f"{label}: the archive of {ctx.version} from the GitHub release matches its sums and runs")
    def _():
        retry(f"the archive of {ctx.version} on the GitHub release", lambda: put(ctx.version), WAIT)

    t = Tx0(label, [installed], sb, ctx.version, bin_dir=bin_dir)
    after_update(label, t, old)
    use_suite(t)

    @check(f"{label}: uninstall by deleting the binary")
    def _():
        installed.unlink()

    leftovers(label, sb, [installed])


def channel_npm(ctx):
    label = "npm"
    npm = shutil.which("npm")
    sb = Sandbox(ctx.tmp, label)
    sb.mark()
    prefix = sb.root / "npm-prefix"
    sb.env["npm_config_prefix"] = str(prefix)
    bin_dir = prefix if WINDOWS else prefix / "bin"
    command = bin_dir / ("tx0.cmd" if WINDOWS else "tx0")

    def npm_(*args):
        return run([npm, *args], cwd=sb.root, env=sb.env, timeout=900)

    old = update_from(ctx, label, lambda: npm_("install", "-g", f"@tx0/cli@{ctx.previous}")[0] == 0, sb, [command])

    @check(f"{label}: @tx0/cli {ctx.version} installs from the registry")
    def _():
        expect(npm, "no npm command")
        retry(f"@tx0/cli@{ctx.version} on the npm registry",
              lambda: npm_("view", f"@tx0/cli@{ctx.version}", "version")[1].strip() == ctx.version, WAIT)
        # A pre-release is published under its own dist-tag, so `npm update` keeps to `latest`.
        if old is not None and not ctx.prerelease:
            code, out, err = npm_("update", "-g", "@tx0/cli")
        else:
            code, out, err = npm_("install", "-g", f"@tx0/cli@{ctx.version}")
        expect(code == 0, f"exit {code}: {out} {err}")
        code, out, err = run([command, "--version"], env=sb.env)
        expect(out == f"tx0 {ctx.version}\n", f"{code} {out!r} {err!r}")

    t = Tx0(label, [command], sb, ctx.version, bin_dir=bin_dir)
    after_update(label, t, old)
    use_suite(t)

    @check(f"{label}: npm uninstall -g @tx0/cli removes the command and the packages")
    def _():
        code, out, err = npm_("uninstall", "-g", "@tx0/cli")
        expect(code == 0, f"exit {code}: {out} {err}")
        rest = [str(p.relative_to(prefix)) for p in prefix.rglob("*") if "tx0" in str(p) and not p.is_dir()]
        expect(not rest, f"left in the prefix: {rest}")
        shutil.rmtree(prefix)

    leftovers(label, sb, [command])


def channel_pip(ctx):
    label = "pip"
    sb = Sandbox(ctx.tmp, label)
    venv = sb.root / "venv"
    bin_dir = venv / ("Scripts" if WINDOWS else "bin")
    python = bin_dir / ("python.exe" if WINDOWS else "python")
    command = bin_dir / EXE

    def pip_(*args):
        return run([python, "-m", "pip", *args], env=sb.env, timeout=900)

    @check(f"{label}: a fresh virtual environment")
    def _():
        code, out, err = run([sys.executable, "-m", "venv", venv], env=sb.env)
        expect(code == 0, f"venv: {out} {err}")
        sb.mark()

    old = update_from(ctx, label, lambda: pip_("install", f"tx0=={pep440(ctx.previous)}")[0] == 0, sb, [command])

    @check(f"{label}: pip install -U tx0 brings {pep440(ctx.version)} from PyPI")
    def _():
        def listed():
            text = fetch(f"https://pypi.org/pypi/tx0/{pep440(ctx.version)}/json")
            return text is not None and pep440(ctx.version) in text
        retry(f"tx0 {pep440(ctx.version)} on PyPI", listed, WAIT)
        pre = ["--pre"] if ctx.prerelease else []
        # The index pip reads can lag behind the JSON API for a few minutes.
        retry(f"tx0 {pep440(ctx.version)} from the PyPI index",
              lambda: pip_("install", "-U", *pre, f"tx0=={pep440(ctx.version)}")[0] == 0, WAIT)
        code, out, err = run([command, "--version"], env=sb.env)
        expect(out == f"tx0 {ctx.version}\n", f"{code} {out!r} {err!r}")

    t = Tx0(label, [command], sb, ctx.version, bin_dir=bin_dir)
    after_update(label, t, old)
    use_suite(t)

    @check(f"{label}: pip uninstall tx0 removes the command")
    def _():
        code, out, err = run([python, "-m", "pip", "uninstall", "-y", "tx0"], env=sb.env, timeout=300)
        expect(code == 0 and not command.exists(), f"exit {code}: {out} {err}")
        shutil.rmtree(venv)

    leftovers(label, sb, [command])


def channel_docker(ctx):
    label = "docker"
    sb = Sandbox(ctx.tmp, label)
    image = f"{IMAGE}:{ctx.version}"
    pulled = []
    if ctx.previous:
        @check(f"{label}: the image of the previous release {ctx.previous} runs")
        def _():
            old = f"{IMAGE}:{ctx.previous}"
            if run(["docker", "pull", old], timeout=600)[0] != 0:
                raise Skip(f"{old} cannot be pulled")
            pulled.append(old)
            code, out, err = run(["docker", "run", "--rm", old, "--version"], timeout=300)
            expect(out == f"tx0 {ctx.previous}\n", f"{code} {out!r} {err!r}")

    @check(f"{label}: {image} pulls")
    def _():
        retry(image, lambda: run(["docker", "pull", image], timeout=600)[0] == 0, WAIT)
        pulled.append(image)

    if image in pulled:
        docker_suite(label, image, sb, ctx.version)

    @check(f"{label}: docker rmi removes the images")
    def _():
        for tag in pulled:
            code, out, err = run(["docker", "rmi", "--force", tag], timeout=300)
            expect(code == 0 and run(["docker", "image", "inspect", tag])[0] != 0, f"{tag}: {out} {err}")


def channel_cargo(ctx):
    label = "cargo"
    sb = Sandbox(ctx.tmp, label)
    sb.mark()
    root = sb.root / "cargo-root"
    command = root / "bin" / EXE

    @check(f"{label}: cargo install --git --tag v{ctx.version} builds and installs tx0")
    def _():
        code, out, err = run(["cargo", "install", "--locked", "--git", f"https://github.com/{REPO}", "--tag",
                              f"v{ctx.version}", "--root", root, "tx0"],
                             env=sb.env,
                             timeout=3600)
        expect(code == 0, f"exit {code}: {err[-3000:]}")

    use_suite(Tx0(label, [command], sb, ctx.version, bin_dir=root / "bin"))

    @check(f"{label}: cargo uninstall tx0 removes the command")
    def _():
        code, out, err = run(["cargo", "uninstall", "--root", root, "tx0"], timeout=300)
        expect(code == 0 and not command.exists(), f"exit {code}: {out} {err}")

    leftovers(label, sb, [command])


if __name__ == "__main__":
    sys.exit(main())
