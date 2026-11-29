#!/usr/bin/env bash
# Packs a tx0 binary the way the release publishes it.
#
# usage: packaging/archive.sh TARGET VERSION BINARY OUT_DIR
#
# Writes OUT_DIR/tx0-v<VERSION>-<TARGET>.tar.gz (.zip for Windows targets), holding a
# directory of the same name with the binary, README.md, both licenses and THIRD_PARTY.md,
# and next to it the archive's SHA-256 sum in a .sha256 file. These are the names that
# install.sh and install.ps1 download. Run from the root of the repository.
set -euo pipefail

target=${1:?target}
version=${2:?version}
binary=${3:?binary}
out=${4:?out dir}
name="tx0-v${version}-${target}"

mkdir -p "${out}/${name}"
cp README.md LICENSE-MIT LICENSE-APACHE THIRD_PARTY.md "${out}/${name}/"
case ${target} in
  *windows*)
    cp "${binary}" "${out}/${name}/tx0.exe"
    archive="${name}.zip"
    (cd "${out}" && 7z a -tzip "${archive}" "${name}" > /dev/null)
    ;;
  *)
    cp "${binary}" "${out}/${name}/tx0"
    chmod 755 "${out}/${name}/tx0"
    archive="${name}.tar.gz"
    (cd "${out}" && tar -czf "${archive}" "${name}")
    ;;
esac
rm -r "${out:?}/${name}"
cd "${out}"
if command -v sha256sum > /dev/null; then sha256sum "${archive}"; else shasum -a 256 "${archive}"; fi > "${archive}.sha256"
cat "${archive}.sha256"
