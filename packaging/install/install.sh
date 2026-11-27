#!/bin/sh
# Installs tx0 from its GitHub releases: https://github.com/tx0io/tx0
#
#   curl -LsSf https://tx0.io/install.sh | sh
#
# TX0_VERSION        a version to install, such as 0.1.0 (default: the latest release)
# TX0_INSTALL_DIR    where to put the binary (default: ~/.local/bin)
# TX0_DOWNLOAD_BASE  a mirror to download from instead of the GitHub releases (needs
#                    TX0_VERSION); the files are read from <base>/v<version>/, laid out
#                    as on the release page
#
# The archive is checked against its published SHA-256 sum before anything is installed.
# Nothing is written outside the install directory, and no root rights are needed.
set -eu

repo="https://github.com/tx0io/tx0"

say() { printf 'tx0: %s\n' "$*" >&2; }
fail() { say "$*"; exit 1; }
has() { command -v "$1" > /dev/null 2>&1; }

# download DIR URL...: saves each URL in DIR under its last path segment. One process
# fetches all of them, so the connections (and the redirect to the asset host) are set up
# once; curl 7.66 and later fetch them side by side, over one HTTP/2 connection where the
# server offers it.
download() {
  to=$1
  shift
  if has curl; then
    set -- "$@" --
    while [ "$1" != -- ]; do
      set -- "$@" "$1" -o "$to/${1##*/}"
      shift
    done
    shift
    parallel=
    case $(curl --version | sed -n '1s/^curl \([0-9]*\)\.\([0-9]*\).*/\1 \2/p') in
      [8-9]\ * | [1-9][0-9]\ * | 7\ 6[6-9] | 7\ [7-9][0-9]) parallel=--parallel ;;
    esac
    curl --proto '=https' --tlsv1.2 -fsSL $parallel "$@"
  elif has wget; then
    wget --https-only -q -P "$to" "$@"
  else
    fail "needs curl or wget to download"
  fi
}

# the tag of the latest release, from where github.com/.../releases/latest redirects to;
# the redirect is read, not followed, which saves loading the release page
latest() {
  if has curl; then
    url=$(curl --proto '=https' --tlsv1.2 -fsSI -o /dev/null -w '%{redirect_url}' "$repo/releases/latest")
  else
    url=$(wget --https-only -q -S --spider --max-redirect=0 "$repo/releases/latest" 2>&1 | sed -n 's/^ *[Ll]ocation: *//p' | tail -n 1)
  fi
  tag=${url##*/tag/}
  case $tag in v[0-9]*) printf '%s\n' "$tag" ;; *) fail "could not find the latest release at $repo/releases" ;; esac
}

sha256() {
  if has sha256sum; then sha256sum "$1" | cut -d ' ' -f 1
  elif has shasum; then shasum -a 256 "$1" | cut -d ' ' -f 1
  elif has openssl; then openssl dgst -sha256 "$1" | sed 's/^.*= *//'
  else fail "needs sha256sum, shasum or openssl to check the download"
  fi
}

case $(uname -s) in
  Linux) os=unknown-linux-musl ;;
  Darwin) os=apple-darwin ;;
  *) fail "no build for $(uname -s); on Windows, use install.ps1. Other ways: $repo#installation" ;;
esac
case $(uname -m) in
  x86_64 | amd64) arch=x86_64 ;;
  aarch64 | arm64) arch=aarch64 ;;
  *) fail "no build for $(uname -m); other ways to install: $repo#installation" ;;
esac
# a shell running under Rosetta reports x86_64; the native build is the better choice
if [ "$os" = apple-darwin ] && [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2> /dev/null || echo 0)" = 1 ]; then
  arch=aarch64
fi
target="$arch-$os"

if [ -n "${TX0_VERSION:-}" ]; then
  tag="v${TX0_VERSION#v}"
elif [ -n "${TX0_DOWNLOAD_BASE:-}" ]; then
  fail "TX0_DOWNLOAD_BASE needs TX0_VERSION, the version to install"
else
  tag=$(latest)
fi
base="${TX0_DOWNLOAD_BASE:-$repo/releases/download}"
base="${base%/}/$tag"
name="tx0-$tag-$target"
dir="${TX0_INSTALL_DIR:-$HOME/.local/bin}"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading tx0 ${tag#v} for $target"
download "$tmp" "$base/$name.tar.gz" "$base/$name.tar.gz.sha256" ||
  fail "could not download $name.tar.gz and its SHA-256 sum from $base"
[ -s "$tmp/$name.tar.gz.sha256" ] || fail "could not download the SHA-256 sum of $name.tar.gz"

want=$(cut -d ' ' -f 1 < "$tmp/$name.tar.gz.sha256")
got=$(sha256 "$tmp/$name.tar.gz")
[ -n "$want" ] && [ "$want" = "$got" ] || fail "the SHA-256 sum of $name.tar.gz does not match the published one; nothing was installed"

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$dir"
cp "$tmp/$name/tx0" "$dir/tx0.new"
chmod 755 "$dir/tx0.new"
mv -f "$dir/tx0.new" "$dir/tx0"
say "installed $("$dir/tx0" --version 2> /dev/null || echo tx0) to $dir/tx0"

case ":${PATH}:" in
  *":$dir:"*) ;;
  *)
    say "$dir is not on your PATH. Add it, for example in ~/.profile or your shell's rc file:"
    # shellcheck disable=SC2016 # $PATH is meant literally, for the user to paste
    printf '\n    export PATH="%s:$PATH"\n\n' "$dir" >&2
    ;;
esac
