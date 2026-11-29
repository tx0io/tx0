#!/usr/bin/env python3
"""Records what g++ adds to the built-in profile for C++, as profile lines.

    python3 -I crates/c-preprocess/profiles/capture_cxx.py [g++] > crates/c-preprocess/profiles/gcc-x86_64-linux-gnu-cxx.txt

For each C++ standard: a `flag std -std=...` line for every macro that g++ defines
differently from the C profile beside this script, or not at all. Then `cxx-builtin` and
`cxx-attribute` lines: g++'s answers to `__has_builtin` and `__has_cpp_attribute` for
the names the bundled libc++ headers ask about. Run it with the same version of GCC as
the C profile was recorded with.
"""

import os
import re
import struct
import subprocess
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
STDS = ["c++98", "c++11", "c++14", "c++17", "c++20", "c++23", "c++26",
        "gnu++98", "gnu++11", "gnu++14", "gnu++17", "gnu++20", "gnu++23", "gnu++26"]


def run(gxx, args, text=""):
    return subprocess.run([gxx, *args], input=text, capture_output=True, text=True, check=True).stdout


def macros(gxx, std):
    out = {}
    for line in run(gxx, ["-dM", "-E", "-x", "c++", f"-std={std}", "-"]).splitlines():
        name_value = line[len("#define "):]
        name = re.match(r"[A-Za-z0-9_]+(\([^)]*\))?", name_value).group(0)
        out[name.split("(")[0]] = name_value
    return out


def libcxx_names():
    """The names libc++ asks `__has_builtin` and `__has_cpp_attribute` about."""
    data = open(os.path.join(HERE, "..", "vendor", "libcxx.pack"), "rb").read()
    count = struct.unpack_from("<I", data, 8)[0]
    at, listed = 12, []
    for _ in range(count):
        n = struct.unpack_from("<H", data, at)[0]
        at += 2 + n
        listed.append(struct.unpack_from("<III", data, at))
        at += 12
    builtins, attributes = set(), set()
    for offset, packed, _ in listed:
        text = zlib.decompress(data[at + offset:at + offset + packed], -15).decode(errors="replace")
        builtins |= set(re.findall(r"__has_builtin\(\s*([A-Za-z0-9_]+)\s*\)", text))
        attributes |= set(re.findall(r"__has_cpp_attribute\(\s*([A-Za-z0-9_:]+)\s*\)", text))
    return sorted(builtins), sorted(attributes)


def answers(gxx, kind, names):
    """g++'s answer to `kind(name)` for each name, in C++26 mode."""
    text = "".join(f"#if defined({kind})\nANSWER {n} {kind}({n})\n#endif\n" for n in names)
    out = {}
    for line in run(gxx, ["-E", "-P", "-x", "c++", "-std=gnu++26", "-"], text).splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[0] == "ANSWER":
            out[parts[1]] = int(parts[2].rstrip("L"))
    return out


# The attributes of the C++ standard and common GNU ones, asked about besides libc++'s.
STANDARD_ATTRIBUTES = [
    "assume", "carries_dependency", "deprecated", "fallthrough", "indeterminate", "likely",
    "maybe_unused", "no_unique_address", "nodiscard", "noreturn", "unlikely", "gnu::always_inline",
    "gnu::aligned", "gnu::cold", "gnu::const", "gnu::deprecated", "gnu::format", "gnu::hot",
    "gnu::noinline", "gnu::nonnull", "gnu::pure", "gnu::unused", "gnu::visibility",
]


def bare(name):
    """An attribute name without the underscores around its scope and name."""
    def strip(part):
        return part[2:-2] if part.startswith("__") and part.endswith("__") and len(part) > 4 else part
    return "::".join(strip(p) for p in name.split("::"))


def main():
    gxx = sys.argv[1] if len(sys.argv) > 1 else "g++"
    base = {}
    for line in open(os.path.join(HERE, "gcc-x86_64-linux-gnu.txt")):
        if line.startswith("define "):
            value = line[len("define "):].rstrip("\n")
            base[re.match(r"[A-Za-z0-9_]+", value).group(0)] = value
    version = run(gxx, ["-dumpfullversion"]).strip()
    print(f"# C++ additions to the built-in profile, recorded from g++ {version} by capture_cxx.py")
    for std in STDS:
        cxx = macros(gxx, std)
        flag = f"flag std -std={std}"
        for name in sorted(base):
            if name not in cxx:
                print(f"{flag} undef {name}")
        for name in sorted(cxx):
            if base.get(name) != cxx[name]:
                print(f"{flag} define {cxx[name]}")
    builtins, attributes = libcxx_names()
    attributes = sorted(set(attributes) | set(STANDARD_ATTRIBUTES))
    for name, value in sorted(answers(gxx, "__has_builtin", builtins).items()):
        if value:
            print(f"cxx-builtin {name} {value}")
    for name, value in sorted(answers(gxx, "__has_cpp_attribute", attributes).items()):
        if value:
            print(f"cxx-attribute {bare(name)} {value}")


if __name__ == "__main__":
    main()
