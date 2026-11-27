"""Builds a tx0 wheel around a prebuilt binary, for one platform.

usage: python3 packaging/wheel.py BINARY VERSION TARGET OUT_DIR

VERSION is the workspace version (such as 0.1.0-alpha.1) and is written in its PEP 440
form (0.1.0a1). TARGET is the Rust target the binary was built for; it decides the wheel's
platform tags. The wheel holds the binary as a script, so installing it puts `tx0` on the
PATH; there is no Python code in it. Only the standard library is used, and the output is
the same for the same input.
"""

import base64
import hashlib
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
README = ROOT / "packaging" / "pypi" / "README.md"
LICENSES = [ROOT / "LICENSE-MIT", ROOT / "LICENSE-APACHE"]
SUMMARY = "A static analyzer for code quality and security, for editors, CI and coding agents"

# The Linux binaries are static, so one wheel serves glibc and musl systems alike. The macOS
# versions are the oldest that Rust supports for each architecture.
PLATFORMS = {
    "x86_64-unknown-linux-musl": "manylinux_2_17_x86_64.manylinux2014_x86_64.musllinux_1_2_x86_64",
    "aarch64-unknown-linux-musl": "manylinux_2_17_aarch64.manylinux2014_aarch64.musllinux_1_2_aarch64",
    "x86_64-apple-darwin": "macosx_10_12_x86_64",
    "aarch64-apple-darwin": "macosx_11_0_arm64",
    "x86_64-pc-windows-msvc": "win_amd64",
    "aarch64-pc-windows-msvc": "win_arm64",
}


def pep440(version: str) -> str:
    """0.1.0 stays, 0.1.0-alpha.1 becomes 0.1.0a1, -beta.2 b2, -rc.3 rc3.

    Other pre-releases keep their kind's letter and the last number in them, so that the
    rehearsal tags of the release workflow (0.0.0-rc.ci1) still give a valid version.
    """
    match = re.fullmatch(r"(\d+\.\d+\.\d+)(?:-(alpha|beta|rc)\.?[0-9A-Za-z.-]*?(\d+))?", version)
    if not match:
        raise SystemExit(f"wheel.py: no PEP 440 form for the version {version}")
    core, kind, number = match.groups()
    return core + ({"alpha": "a", "beta": "b", "rc": "rc"}[kind] + number if kind else "")


def digest(data: bytes) -> str:
    return "sha256=" + base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()


def build(binary: Path, version: str, target: str, out: Path) -> Path:
    platform = PLATFORMS.get(target)
    if platform is None:
        raise SystemExit(f"wheel.py: no wheel platform for the target {target}")
    version = pep440(version)
    exe = "tx0.exe" if "windows" in target else "tx0"
    dist_info = f"tx0-{version}.dist-info"
    metadata = "\n".join([
        "Metadata-Version: 2.4",
        "Name: tx0",
        f"Version: {version}",
        f"Summary: {SUMMARY}",
        "Author: Ole Meyer",
        "License-Expression: MIT OR Apache-2.0",
        "License-File: LICENSE-MIT",
        "License-File: LICENSE-APACHE",
        "Project-URL: Homepage, https://tx0.io",
        "Project-URL: Source, https://github.com/tx0io/tx0",
        "Project-URL: Changelog, https://github.com/tx0io/tx0/blob/main/CHANGELOG.md",
        "Keywords: static-analysis,linter,sast,lsp,mcp",
        "Classifier: Development Status :: 3 - Alpha",
        "Classifier: Environment :: Console",
        "Classifier: Intended Audience :: Developers",
        "Classifier: Operating System :: MacOS",
        "Classifier: Operating System :: Microsoft :: Windows",
        "Classifier: Operating System :: POSIX :: Linux",
        "Classifier: Programming Language :: Rust",
        "Classifier: Topic :: Software Development :: Quality Assurance",
        "Description-Content-Type: text/markdown",
        "",
        README.read_text(encoding="utf-8"),
    ])
    wheel = "\n".join([
        "Wheel-Version: 1.0",
        "Generator: tx0 packaging/wheel.py",
        "Root-Is-Purelib: false",
        *[f"Tag: py3-none-{tag}" for tag in platform.split(".")],
        "",
    ])
    files = [
        (f"tx0-{version}.data/scripts/{exe}", binary.read_bytes(), 0o755),
        (f"{dist_info}/METADATA", metadata.encode(), 0o644),
        (f"{dist_info}/WHEEL", wheel.encode(), 0o644),
        *[(f"{dist_info}/licenses/{p.name}", p.read_bytes(), 0o644) for p in LICENSES],
    ]
    record = "".join(f"{n},{digest(b)},{len(b)}\n" for n, b, _ in files) + f"{dist_info}/RECORD,,\n"
    files.append((f"{dist_info}/RECORD", record.encode(), 0o644))
    out.mkdir(parents=True, exist_ok=True)
    path = out / f"tx0-{version}-py3-none-{platform}.whl"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data, mode in files:
            info = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            info.external_attr = (0o100000 | mode) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, data)
    return path


def main() -> None:
    if len(sys.argv) == 3 and sys.argv[1] == "--pep440":
        print(pep440(sys.argv[2]))
        return
    if len(sys.argv) != 5:
        raise SystemExit(__doc__.strip().splitlines()[2])
    binary, version, target, out = sys.argv[1:]
    print(build(Path(binary), version, target, Path(out)))


if __name__ == "__main__":
    main()
