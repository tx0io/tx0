# tx0

A static analyzer for many languages, built to answer within milliseconds and to give the
same answer every time.

tx0 is meant to run all the time: in the editor on every edit, in the hooks of coding agents
after every change, and in CI. It finds bugs and security problems, explains them and fixes
them where a fix is safe. Analysis results are cached by the fingerprints of everything they
depend on, so most answers are lookups and a change costs time in proportion to what it
touches.

**Status:** early. The foundation of the engine is in place: fingerprints, incremental
computation, a content-addressed store and a file index. Parsers and rules follow. Nothing
here is ready for use yet.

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
| [`tx0-fingerprint`](crates/fingerprint) | BLAKE3 fingerprints in named domains, and a fixed encoding for hashing values |
| [`tx0-query`](crates/query) | Incremental computation with early cutoff |
| [`tx0-store`](crates/store) | Content-addressed store for immutable objects |
| [`tx0-index`](crates/index) | File index that reads only changed files, and a Merkle tree over it |
| [`tx0-testkit`](crates/testkit) | Deterministic generators and seeded test cases |

[ARCHITECTURE.md](ARCHITECTURE.md) describes how the parts fit together.

## Building and testing

```
cargo test
TX0_CASES=100000 cargo test --release    # more generated cases
TX0_SEED=1234 cargo test <name>          # replay one generated case
cargo xtask policy                       # repository checks
```

Generated tests print the seed of any failing case, so every failure can be replayed.

## License

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option. Contributions are accepted under the
same terms.
