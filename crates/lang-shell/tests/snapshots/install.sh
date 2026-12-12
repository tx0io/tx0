#!/usr/bin/env bash
# Installs the tool into a prefix.
set -eu

PREFIX="${PREFIX:-/usr/local}"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

usage() {
  cat <<USAGE
usage: $0 [--prefix DIR]
USAGE
}

while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) PREFIX=$2; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown: $1" >&2; exit 1 ;;
  esac
  shift
done

cd "$TMP" || exit 1
curl -fsSL "https://example.org/tool-$(uname -s).tar.gz" | tar xz
if ! command -v tool >/dev/null 2>&1; then
  install -m 755 tool "$PREFIX/bin/tool" && echo "installed"
fi
for f in *.conf; do cp "$f" /etc/tool/ ; done
(( count = ${#files[@]} + 1 ))
