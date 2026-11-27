<!--
Thank you for the change. CONTRIBUTING.md describes what a change needs in order to be merged.
-->

## Summary

<!-- What the change does and why. Link the issue it closes, if there is one. -->

## Tests

<!-- The property a new test states, or the smallest case that failed before a fix. -->

## Checklist

- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` and `cargo xtask policy` pass.
- [ ] A bug fix comes with the smallest case that failed before it.
- [ ] Nothing that reaches an output depends on `HashMap` iteration, clocks, environment variables or wall-clock limits.
- [ ] No new dependency, or it was discussed first and is listed in `dependencies.toml`.
- [ ] A changed fingerprint encoding has a new domain version.
- [ ] For rule changes: `docs/rules.md` is regenerated with `cargo xtask docs`.

## Independent implementation

- [ ] This change is my own work. It does not copy or paraphrase code, rule descriptions, documentation or examples from other analyzers, and I did not consult analyzers whose licenses restrict competing use while writing it.

<!-- When a rule follows a well-known concept, name a public source for it here: a language
specification, a CWE entry, or the documentation of a permissively licensed tool. -->
