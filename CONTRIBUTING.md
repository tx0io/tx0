# Contributing

Thank you for considering a contribution. This page lists what a change needs in order to
be merged. Everyone taking part is expected to follow the
[code of conduct](CODE_OF_CONDUCT.md).

## Issues

The issue forms ask for what is needed to act on a report: a bug, a false positive, a rule
request or a language request. For a false positive, the smallest code that still gets the
finding helps the most. Vulnerabilities are reported privately, as described in
[SECURITY.md](SECURITY.md).

## Before sending a change

```
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
cargo xtask policy
cargo xtask lint-architecture
cargo xtask docs        # when rules changed: regenerates docs/rules.md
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

The pull request template repeats these points as a checklist.

## Commit messages

A short summary line in the imperative mood, a blank line, then what changed and why, wrapped
at 72 columns.

## Independent implementation

tx0 is written from scratch. Its rules, texts, examples and code are the project's own work,
so that everyone can use them under MIT or Apache-2.0.

When you contribute:

- Do not copy or paraphrase code, rule descriptions, documentation or examples from other
  analyzers, whatever their license. Concepts are fine; wording and code are not.
- Do not consult the source code, rule pages or documentation of analyzers under licenses
  that restrict competing use, and do not run such analyzers while working on tx0.
- Write rule summaries that describe what happens in the code, in your own words, and
  examples you made up or reduced from real code you are allowed to use.
- When a rule follows a well-known concept, name a public source for it in the pull request:
  a language specification, CWE, or the documentation of a permissively licensed tool.
- Do not use identifiers from other tools' rule catalogs in code, docs or commit messages.
  `cargo xtask policy` checks for the common forms.

AI-assisted contributions follow the same rules. You are responsible for what you submit:
check that generated text and code are not reproduced from other projects, and do not point
the tool at the material listed above. If you are unsure whether something may be used, ask
in the pull request before you add it.

## License

By contributing, you confirm that you wrote the contribution yourself or have the right to
submit it, and you agree that it is licensed under the MIT license and the Apache License
2.0, as the rest of the project.
