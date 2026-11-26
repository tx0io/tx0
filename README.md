# tx0

A static analyzer for many languages, built to answer within milliseconds and to give the
same answer every time.

tx0 is meant to run all the time: in the editor on every edit, in the hooks of coding agents
after every change, and in CI. It finds bugs and security problems, explains them and fixes
them where a fix is safe. Analysis results are cached by the fingerprints of everything they
depend on, so most answers are lookups and a change costs time in proportion to what it
touches.

**Status:** early. The foundation of the engine is in place: fingerprints, incremental
computation, a content-addressed store, a file index that follows git's rules and stays
current from change notifications, and the output formats for findings. Parsers and rules
follow. Nothing here is ready for use yet.

On the Linux kernel (97 000 files), `tx0 watch` brings its index up to date within half a
millisecond of a change, and a cold scan takes about half a second on a laptop.

## Principles

- **Fast by design.** Every interactive answer within 100 ms, every edit within 10 ms for
  checks inside one file. Speed comes from not doing work: unchanged files are not read,
  unchanged results are not recomputed, and equal subtrees are not compared.
- **Reproducible.** The same inputs give byte-identical output on every machine, with any
  number of threads and in any order of edits. An incremental result always equals a
  computation from scratch, and the test suite checks this on random histories.
- **Few, precise findings.** A rule is enabled by default only when its precision has been
  measured on code its authors have not seen.
- **Open to extension.** Languages, rules, library models and presets are packages. Anyone
  can write and publish them.
- **Built here.** The parsers, the engine, the formats and the test harness are written in
  this repository. Outside code is limited to reference implementations of cryptographic
  primitives ([dependencies.toml](dependencies.toml)).

## Layout

| Crate | Purpose |
|---|---|
| [`tx0`](crates/cli) | The command: `status`, `tree`, `diff` and `watch` |
| [`tx0-format`](crates/format) | Versioned binary format for artifacts, read without copying and validated once |
| [`tx0-json`](crates/json) | Strict JSON reader and byte-stable writer |
| [`tx0-rpc`](crates/rpc) | JSON-RPC 2.0 messages, framed for language servers and for tool servers |
| [`tx0-toml`](crates/toml) | Strict TOML 1.0 reader with located errors, and a canonical writer |
| [`tx0-fingerprint`](crates/fingerprint) | BLAKE3 fingerprints in named domains, and a fixed encoding for hashing values |
| [`tx0-query`](crates/query) | Incremental computation with early cutoff |
| [`tx0-store`](crates/store) | Content-addressed stores: append-only segments with collection to a budget, and a plain directory layout |
| [`tx0-index`](crates/index) | File index that reads only changed files, git-compatible ignore rules, a Merkle tree |
| [`tx0-config`](crates/config) | The rule catalog, `tx0.toml`, and which rules apply to a file and why |
| [`tx0-diagnostics`](crates/diagnostics) | Findings and fixes, written for people, as JSON lines and as SARIF |
| [`tx0-sys`](crates/sys) | Change notifications from the operating system; the only crate with `unsafe` |
| [`tx0-testkit`](crates/testkit) | Generated tests with shrinking to minimal cases, snapshots, replay by seed |

[ARCHITECTURE.md](ARCHITECTURE.md) describes how the parts fit together.

## Building and testing

```
cargo test
TX0_CASES=100000 cargo test --release    # more generated cases
TX0_SEED=1234 cargo test <name>          # replay one generated case
cargo xtask policy                       # repository checks
```

Generated tests shrink a failing case to a minimal one and print how to replay it.
Snapshot tests are updated with `TX0_UPDATE_SNAPSHOTS=1`.

## License

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option. Contributions are accepted under the
same terms.
