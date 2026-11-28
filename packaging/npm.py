"""Lays out the npm packages of tx0, ready for `npm pack` or `npm publish`.

usage: python3 packaging/npm.py main VERSION OUT_DIR
       python3 packaging/npm.py platform VERSION TARGET BINARY OUT_DIR
       python3 packaging/npm.py tag VERSION

`main` writes the package `@tx0/cli`, whose command `tx0` runs the binary from the platform
package npm installed next to it (the packages are its optional dependencies, each limited to one
`os` and `cpu`). `platform` writes the package with the binary for one Rust target. `tag`
prints the dist-tag to publish a version under: `latest` for releases, and the kind of a
pre-release (`alpha`, `beta`, `rc`) otherwise, so that pre-releases never become `latest`.
"""

import json
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HERE = ROOT / "packaging" / "npm"
DESCRIPTION = "A static analyzer for code quality and security, for editors, CI and coding agents"

# Rust target: (npm package, os, cpu, what the README calls the platform)
TARGETS = {
    "x86_64-unknown-linux-musl": ("@tx0/linux-x64", "linux", "x64", "Linux on x86_64, linked statically"),
    "aarch64-unknown-linux-musl": ("@tx0/linux-arm64", "linux", "arm64", "Linux on arm64, linked statically"),
    "x86_64-apple-darwin": ("@tx0/darwin-x64", "darwin", "x64", "macOS on x86_64"),
    "aarch64-apple-darwin": ("@tx0/darwin-arm64", "darwin", "arm64", "macOS on Apple silicon"),
    "x86_64-pc-windows-msvc": ("@tx0/win32-x64", "win32", "x64", "Windows on x86_64"),
    "aarch64-pc-windows-msvc": ("@tx0/win32-arm64", "win32", "arm64", "Windows on arm64"),
}

COMMON = {
    "homepage": "https://tx0.io",
    "repository": {"type": "git", "url": "git+https://github.com/tx0io/tx0.git"},
    "license": "MIT OR Apache-2.0",
}


def write_json(path: Path, value: dict) -> None:
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def licenses(out: Path) -> None:
    for name in ["LICENSE-MIT", "LICENSE-APACHE"]:
        shutil.copyfile(ROOT / name, out / name)


def main_package(version: str, out: Path) -> None:
    (out / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(HERE / "cli" / "bin" / "tx0.js", out / "bin" / "tx0.js")
    (out / "bin" / "tx0.js").chmod(0o755)
    shutil.copyfile(HERE / "cli" / "README.md", out / "README.md")
    licenses(out)
    write_json(out / "package.json", {
        "name": "@tx0/cli",
        "version": version,
        "description": DESCRIPTION,
        **COMMON,
        "keywords": ["static-analysis", "linter", "sast", "lsp", "mcp"],
        "bin": {"tx0": "bin/tx0.js"},
        "files": ["bin", "README.md", "LICENSE-MIT", "LICENSE-APACHE"],
        "engines": {"node": ">=18"},
        "optionalDependencies": {package: version for package, *_ in TARGETS.values()},
    })


def platform_package(version: str, target: str, binary: Path, out: Path) -> None:
    if target not in TARGETS:
        raise SystemExit(f"npm.py: no npm package for the target {target}")
    package, os, cpu, platform = TARGETS[target]
    exe = "tx0.exe" if os == "win32" else "tx0"
    (out / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(binary, out / "bin" / exe)
    (out / "bin" / exe).chmod(0o755)
    licenses(out)
    (out / "README.md").write_text(
        f"# {package}\n\n"
        f"The `tx0` binary for {platform}. This package is installed by the package\n"
        "[@tx0/cli](https://www.npmjs.com/package/@tx0/cli); install that one instead.\n\n"
        "Website: https://tx0.io\n",
        encoding="utf-8",
    )
    write_json(out / "package.json", {
        "name": package,
        "version": version,
        "description": f"The tx0 binary for {platform}. Install the package @tx0/cli instead.",
        **COMMON,
        "os": [os],
        "cpu": [cpu],
        "files": ["bin", "README.md", "LICENSE-MIT", "LICENSE-APACHE"],
    })


def tag(version: str) -> str:
    match = re.fullmatch(r"\d+\.\d+\.\d+(?:-([0-9A-Za-z.-]+))?", version)
    if not match:
        raise SystemExit(f"npm.py: {version} is not a version")
    pre = match.group(1)
    if pre is None:
        return "latest"
    kind = re.match(r"[A-Za-z]+", pre)
    return kind.group(0).lower() if kind else "next"


def main() -> None:
    args = sys.argv[1:]
    if len(args) == 3 and args[0] == "main":
        main_package(args[1], Path(args[2]))
    elif len(args) == 5 and args[0] == "platform":
        platform_package(args[1], args[2], Path(args[3]), Path(args[4]))
    elif len(args) == 2 and args[0] == "tag":
        print(tag(args[1]))
    else:
        raise SystemExit("\n".join(__doc__.strip().splitlines()[2:5]))


if __name__ == "__main__":
    main()
