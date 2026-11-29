"""Sets the version of the workspace in Cargo.toml and Cargo.lock, for a test build.

usage: python3 packaging/e2e/version.py VERSION

The install tests need a second, older build to update from. This writes VERSION where
`cargo xtask release` writes it (the workspace version, the exact versions the workspace
crates require of each other, and their entries in Cargo.lock) without building the xtask
and without touching CHANGELOG.md. Undo it with `git checkout -- Cargo.toml Cargo.lock`.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def manifest(text, version):
    section = ""
    done = False
    out = []
    for line in text.splitlines(keepends=True):
        if line.startswith("["):
            section = line.strip()
        if section == "[workspace.package]" and not done and line.startswith("version = "):
            line = f'version = "{version}"\n'
            done = True
        elif section == "[workspace.dependencies]" and "path = " in line:
            line = re.sub(r'version = "=[^"]*"', f'version = "={version}"', line)
        out.append(line)
    if not done:
        raise SystemExit("version.py: Cargo.toml has no version in [workspace.package]")
    return "".join(out)


def lock(text, version):
    blocks = text.split("[[package]]")
    for i, block in enumerate(blocks[1:], 1):
        if "\nsource = " not in block:
            blocks[i] = re.sub(r'(?m)^version = ".*"$', f'version = "{version}"', block, count=1)
    return "[[package]]".join(blocks)


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__.strip().splitlines()[2])
    version = sys.argv[1]
    for name, change in [("Cargo.toml", manifest), ("Cargo.lock", lock)]:
        path = ROOT / name
        path.write_text(change(path.read_text(encoding="utf-8"), version), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
