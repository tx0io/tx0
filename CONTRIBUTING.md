# Contributing

Thank you for considering a contribution. This page lists what a change needs in order to
be merged.

## Before sending a change

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
cargo xtask policy
```

CI runs the same commands with warnings as errors, and the generated tests with many more
cases.

## What we look for

- **Tests that state a property.** Prefer a generated test that checks a property against a
  simple model over a list of examples. Use `tx0-testkit`: every case is driven by a seed,
  and a failing seed is printed so it can be replayed with `TX0_SEED`.
- **Every bug becomes a test.** A fix comes with the smallest case that failed before it.
- **Determinism.** No `HashMap` iteration, no clocks, no environment variables and no
  wall-clock limits in anything that reaches an output.
- **Small, readable code.** Code is read far more often than it is written. A change that
  removes code is as welcome as one that adds it.
- **No new dependencies** without a discussion first. See [dependencies.toml](dependencies.toml)
  for the few that exist and why.
- **Fingerprint encodings are stable.** Changing how a value is hashed requires a new domain
  version, since old caches would otherwise return wrong answers.

## Commit messages

A short summary line in the imperative mood, a blank line, then what changed and why, wrapped
at 72 columns.

## License

By contributing, you agree that your contribution is licensed under the MIT license and the
Apache License 2.0, as the rest of the project.
