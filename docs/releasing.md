# Releasing

A release is a tag. Pushing `v<version>` runs `.github/workflows/release.yml`, which builds
tx0 for six targets, tests each archive on its own system, and publishes it everywhere.

## Making a release

```
cargo xtask release 0.2.0          # version in Cargo.toml and Cargo.lock, CHANGELOG section
git diff                           # edit the new CHANGELOG section; it becomes the notes
git commit -am "Release 0.2.0"
git push origin main
git tag v0.2.0 && git push origin v0.2.0
```

`cargo xtask release` moves the entries under `## Unreleased` into a section
`## 0.2.0 - <date>` and leaves an empty `## Unreleased` above it. Versions follow semantic
versioning; a pre-release such as `0.2.0-alpha.1` is marked as a pre-release on GitHub,
becomes `0.2.0a1` on PyPI and is published under the npm dist-tag `alpha`.

## What the workflow does

1. **verify** checks that the tag is `v` plus the workspace version, that `Cargo.lock`
   agrees, and that `CHANGELOG.md` has a section for the version (its text becomes the
   release notes). It also lays out the npm package `@tx0/cli`.
2. **build** compiles `tx0` with `--locked` in the release profile (fat LTO, stripped) on
   native runners:

   | Target | Runner | Archive |
   |---|---|---|
   | x86_64-unknown-linux-musl (static) | ubuntu-24.04 | `.tar.gz` |
   | aarch64-unknown-linux-musl (static) | ubuntu-24.04-arm | `.tar.gz` |
   | x86_64-apple-darwin | macos-15-intel | `.tar.gz` |
   | aarch64-apple-darwin | macos-15 | `.tar.gz` |
   | x86_64-pc-windows-msvc | windows-2025 | `.zip` |
   | aarch64-pc-windows-msvc | windows-11-arm | `.zip` |

   Each archive is `tx0-v<version>-<target>.{tar.gz,zip}` with a directory of the same
   name holding the binary, `README.md`, both licenses and `THIRD_PARTY.md`, plus a `.sha256` file: the names
   that `install.sh` and `install.ps1` download.
3. **e2e** runs `packaging/e2e/e2e.py` on a fresh runner of each system, from the archive
   alone: `tx0 --version`; `tx0 check` on a project with known findings in Go, Python,
   JavaScript, TypeScript and Java (exit code 1, every format, the SARIF checked against
   the structure of SARIF 2.1.0). Then each way to install goes through its whole life:
   the install script of the system (`install.sh` in sh, bash, dash or zsh, BusyBox and an
   Alpine container, piped as `curl | sh` runs it; `install.ps1` in PowerShell 7 and
   Windows PowerShell, and as `irm | iex` runs it) from a local HTTPS mirror laid out like
   tx0.io/download, the archive unpacked by hand, the npm packages from a local registry
   (`npm install -g`, `npm update -g`, `npx`), the wheel from a local package index (`pip
   install`, `pip install -U`), and on Linux the container image. Each channel installs
   the previous release first where one is published (from the GitHub release or
   tx0.io/download), updates, and then uses the new version on the old cache: `check`,
   `hook` with the JSON of a Claude Code hook (exit code 2), `fix`, `lsp` and `mcp` over
   stdio, `watch` noticing a new file, `ui` in a pseudo-terminal, `setup --dry-run`,
   `setup`, `doctor` and `setup --undo`. It ends with the documented uninstall and a
   look for anything left in the home directory besides the cache and configuration
   directories. A damaged archive must be refused by the scripts. The wheel and npm
   tarballs it builds are the ones that are published; nothing is published unless this
   job passes on all six systems. Real projects at fixed tags are checked with all rules.
4. **release** checks the sums, writes `SHA256SUMS`, records build provenance for each
   archive (`actions/attest-build-provenance`) and creates the GitHub release with the
   archives, the sums and the notes.
5. **pypi**, **npm** and **docker** publish the tested wheels, the npm packages (platform
   packages first, then `@tx0/cli`) and the image `ghcr.io/tx0io/tx0` for linux/amd64 and
   linux/arm64 (`latest` only for releases that are not pre-releases). The image is built
   for amd64 and run on a project before it is pushed. Each skips what is published
   already, so a failed job can be rerun.
   With the repository variable `TX0_SKIP_REGISTRIES` set to `true`, a release is
   published on GitHub and tx0.io only, and release-verify checks only those channels.

The install scripts download from tx0.io/download, not from the GitHub release: the site
serves `packaging/install/install.sh` and `install.ps1` as `/install.sh` and
`/install.ps1`, the archives and their `.sha256` files under `/download/<version>/`, and the
latest version in `/download/latest`. The site is static: these files are not kept in git
but put into the site's `public/download/` before it is built. When the release is
published, download its archives and sums, write the version into `latest`, then build and
deploy the site:

```
gh release download v0.2.0 --repo tx0io/tx0 --pattern 'tx0-v0.2.0-*' --dir public/download/0.2.0
echo 0.2.0 > public/download/latest
```

Earlier versions stay in `public/download/` so that `TX0_VERSION` can still install them.
release-verify fails on the install scripts until the site serves the new version.

## Install tests on every change

The CI job **install smoke** runs the same `packaging/e2e/e2e.py` on Linux, macOS (arm64)
and Windows for every push and pull request, from archives it builds the way the release
does (profile dist, `packaging/archive.sh`, without the profile training). The version to
update from is a quick build of the same sources numbered 0.0.9
(`packaging/e2e/version.py`). The job **cargo-install** runs `cargo install --git` from
the commit, checks the installed binary with `packaging/e2e/suite.py use` and uninstalls it
again; it runs on main only.

## After the release

`.github/workflows/release-verify.yml` runs when the release workflow has finished for a
tag, on Linux, macOS and Windows, with nothing built: `curl -LsSf https://tx0.io/install.sh
| sh` (and `irm https://tx0.io/install.ps1 | iex`), the archives of the GitHub release
against their sums and `SHA256SUMS`, `npm install -g @tx0/cli`, `pip install tx0`, and on
Linux the image on ghcr.io and `cargo install --git ... --tag`. Each channel installs the
previous release first, updates, runs the checks above and uninstalls. It waits up to 15
minutes per channel for a registry or the site to show the new version, then fails and says
what is missing. Run it by hand for any version:

```
gh workflow run release-verify.yml --repo tx0io/tx0 -f version=0.2.0
```

The workflow that `tx0 setup` writes pins this action by commit. After a release, set
`ACTION_COMMIT` and `ACTION_TAG` in `crates/cli/src/setup/content.rs` to the commit and tag
just released, so that the next version pins it.

Anyone can check an archive against its provenance:

```
gh attestation verify tx0-v0.2.0-x86_64-unknown-linux-musl.tar.gz --repo tx0io/tx0
```

## Dry runs and rehearsals

`gh workflow run release.yml --ref <branch>` builds and tests everything and publishes
nothing (the input `dry-run` defaults to true). A tag that contains `-rc.ci`, such as
`v0.0.0-rc.ci1` on a commit made with `cargo xtask release 0.0.0-rc.ci1`, runs the whole
workflow but publishes only a draft GitHub release and nothing to the registries; delete
the draft and the tag afterwards:

```
gh release delete v0.0.0-rc.ci1 --repo tx0io/tx0 --yes --cleanup-tag
```

## Settings the owner makes once

- **PyPI Trusted Publishing.** On https://pypi.org/manage/project/tx0/settings/publishing/
  add a GitHub publisher: owner `tx0io`, repository `tx0`, workflow `release.yml`,
  environment left empty. The workflow then publishes with its OIDC token; no PyPI token
  is stored anywhere.
- **npm.** Create a granular access token on npmjs.com with read and write access to the
  packages of the scope `@tx0` (and "bypass two-factor authentication" for automation),
  then add it to the repository: `gh secret set NPM_TOKEN --repo tx0io/tx0`. npm signs
  provenance only for public repositories; the workflow adds `--provenance` once the
  repository is public.
- **GHCR.** The first push creates the package `ghcr.io/tx0io/tx0` as private. Make it
  public under the organization's packages, Package settings, Change visibility, and
  link it to the repository there if GitHub has not.
- **Artifact attestations** need a public repository (or GitHub Enterprise Cloud for
  private ones). While the repository is private, the attestation step fails without
  stopping the release.

## crates.io

`.github/workflows/crates-io.yml` publishes the workspace with crates.io Trusted
Publishing when run by hand on a release tag (`gh workflow run crates-io.yml --ref
v0.2.0`), after the release workflow has finished. It publishes the crates that `tx0`
needs, in the order of their dependencies; `tx0-sym`, `tx0-testkit` and `xtask` have
`publish = false`.

The crates require each other in exactly the workspace version (`version = "=..."` in
`[workspace.dependencies]`), which `cargo xtask release` keeps in step. Dependencies
between workspace crates in `[dev-dependencies]` are plain paths, so that cargo leaves
them out of the published manifests and the crates need not be published in a cycle.

Each crate needs a trusted publisher on crates.io (repository `tx0io/tx0`, workflow
`crates-io.yml`), which can only be added once the crate exists. The first version of each
crate is therefore uploaded once by hand with an API token. crates.io limits how many new
crates one account may create in a short time, so the first upload runs over several hours
unless the limit is raised beforehand.

0.1.0 is not published on crates.io. Until the first version there, the README installs
from the repository with `cargo install --git https://github.com/tx0io/tx0 tx0 --locked`.

To check that everything can be packaged without uploading:

```
cargo publish --workspace --dry-run --locked
```
