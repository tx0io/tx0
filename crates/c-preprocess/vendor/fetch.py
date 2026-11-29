#!/usr/bin/env python3
"""Fetches the C and C++ library headers that tx0 bundles, and packs them.

    python3 -I crates/c-preprocess/vendor/fetch.py [--cache DIR]

For each library in SOURCES: downloads the pinned release tarball (or takes it from the
cache directory), checks its SHA-256, keeps the headers and nothing else, and writes
`<name>.pack` beside this script, with the library's license file and `VERSIONS.toml`.
The packs are checked in; tx0 embeds them and never fetches anything itself. The output
depends only on the tarballs, so running the script again gives the same bytes.

Pack format, all integers little-endian:

    b"TX0PACK1"  u32 count
    count times: u16 path length, path (UTF-8, `/` between parts),
                 u32 offset of the data, u32 compressed length, u32 length
    the data: each file as a raw DEFLATE stream (RFC 1951)
"""

import argparse
import hashlib
import io
import os
import re
import struct
import sys
import tarfile
import urllib.request
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))

SOURCES = {
    "musl": {
        "version": "1.2.5",
        "url": "https://musl.libc.org/releases/musl-1.2.5.tar.gz",
        "sha256": "a9a118bbe84d8764da0ea0d28b3ab3fae8477fc7e4085d90102b8596fc7c75e4",
        "license": "MIT",
        "license_file": "COPYRIGHT",
    },
    "libcxx": {
        "version": "21.1.0",
        "url": "https://github.com/llvm/llvm-project/releases/download/llvmorg-21.1.0/libcxx-21.1.0.src.tar.xz",
        "sha256": "16338b4b99d1b3162e20c26819a595a39b3c1376df45088227d6d38f8ca1b835",
        "license": "Apache-2.0 WITH LLVM-exception",
        "license_file": "LICENSE.TXT",
    },
}

# The architecture whose headers musl's `make install-headers` would install; it matches
# the built-in toolchain profile.
MUSL_ARCH = "x86_64"


def fetch(name, source, cache):
    path = os.path.join(cache, os.path.basename(source["url"]))
    if not os.path.exists(path):
        print(f"{name}: downloading {source['url']}")
        with urllib.request.urlopen(source["url"]) as response:
            data = response.read()
        with open(path, "wb") as out:
            out.write(data)
    data = open(path, "rb").read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != source["sha256"]:
        sys.exit(f"{name}: SHA-256 of {path} is {digest}, not {source['sha256']}")
    return tarfile.open(fileobj=io.BytesIO(data))


def members(tar):
    """The regular files of a tarball by path, without the top directory."""
    files = {}
    for member in tar.getmembers():
        if member.isfile():
            files[member.name.split("/", 1)[1]] = tar.extractfile(member).read()
    return files


def all_types(arch_in, generic_in):
    """musl's bits/alltypes.h, as its tools/mkalltypes.sed makes it."""
    out = []
    for line in (arch_in + generic_in).decode().splitlines(keepends=True):
        m = re.match(r"TYPEDEF (.*) ([^ ]*);$", line.rstrip("\n"))
        if m:
            t, n = m.groups()
            out.append(f"#if defined(__NEED_{n}) && !defined(__DEFINED_{n})\n"
                       f"typedef {t} {n};\n#define __DEFINED_{n}\n#endif\n\n")
            continue
        m = re.match(r"(STRUCT|UNION) * ([^ ]*) (.*);$", line.rstrip("\n"))
        if m:
            kind, n, body = m.groups()
            word = kind.lower()
            out.append(f"#if defined(__NEED_{word}_{n}) && !defined(__DEFINED_{word}_{n})\n"
                       f"{word} {n} {body};\n#define __DEFINED_{word}_{n}\n#endif\n\n")
            continue
        out.append(line)
    return "".join(out).encode()


def musl(files):
    """The headers musl installs for MUSL_ARCH: include/, then the generic and the
    architecture's bits/, and the two generated headers."""
    headers = {}
    for prefix in ["include/", "arch/generic/", f"arch/{MUSL_ARCH}/"]:
        installed = "" if prefix == "include/" else "bits/"
        for path, data in files.items():
            if path.startswith(prefix + installed) and path.endswith(".h"):
                headers[path[len(prefix):]] = data
    arch = f"arch/{MUSL_ARCH}/bits/"
    headers["bits/alltypes.h"] = all_types(files[arch + "alltypes.h.in"], files["include/alltypes.h.in"])
    syscall = files[arch + "syscall.h.in"]
    extra = "".join(line.replace("__NR_", "SYS_", 1) + "\n"
                    for line in syscall.decode().splitlines() if "__NR_" in line)
    headers["bits/syscall.h"] = syscall + extra.encode()
    return headers


def libcxx(files):
    """libc++'s headers, without the frozen C++03 headers, the build files and the
    templates, with the `__config_site` beside this script and the default assertion
    handler."""
    headers = {}
    for path, data in files.items():
        if not path.startswith("include/"):
            continue
        rest = path[len("include/"):]
        if rest.startswith("__cxx03/") or rest.endswith((".in", ".txt", ".imp", ".modulemap")):
            continue
        if "/" not in rest and "." in rest and not rest.endswith(".h"):
            continue
        headers[rest] = data
    headers["__config_site"] = open(os.path.join(HERE, "libcxx-config-site.h"), "rb").read()
    # libc++'s build installs its default assertion handler under this name.
    headers["__assertion_handler"] = files["vendor/llvm/default_assertion_handler.in"]
    return headers


def pack(headers):
    names = sorted(headers)
    blobs = []
    for name in names:
        compressor = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
        blobs.append(compressor.compress(headers[name]) + compressor.flush())
    index = b"TX0PACK1" + struct.pack("<I", len(names))
    offset = 0
    for name, blob in zip(names, blobs):
        encoded = name.encode()
        index += struct.pack("<H", len(encoded)) + encoded
        index += struct.pack("<III", offset, len(blob), len(headers[name]))
        offset += len(blob)
    return index + b"".join(blobs)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", default=os.path.join(HERE, ".cache"))
    args = parser.parse_args()
    os.makedirs(args.cache, exist_ok=True)
    versions = ["# Written by fetch.py: the bundled header sets and where they come from.", ""]
    for name, source in SOURCES.items():
        files = members(fetch(name, source, args.cache))
        headers = musl(files) if name == "musl" else libcxx(files)
        data = pack(headers)
        open(os.path.join(HERE, f"{name}.pack"), "wb").write(data)
        open(os.path.join(HERE, f"{name}-{source['license_file']}"), "wb").write(files[source["license_file"]])
        raw = sum(len(v) for v in headers.values())
        print(f"{name} {source['version']}: {len(headers)} headers, {raw} bytes, packed {len(data)}")
        versions += [f"[{name}]", f'version = "{source["version"]}"', f'url = "{source["url"]}"',
                     f'sha256 = "{source["sha256"]}"', f'license = "{source["license"]}"',
                     f'license_file = "{name}-{source["license_file"]}"', f"headers = {len(headers)}", ""]
    open(os.path.join(HERE, "VERSIONS.toml"), "w").write("\n".join(versions))


if __name__ == "__main__":
    main()
