# tx0

An extremely fast static analyzer, written in Rust. It is built to answer within milliseconds
and to give the same answer every time.

tx0 is meant to run all the time: in the editor on every edit, in the hooks of coding agents
after every change, and in CI. It finds bugs and security problems, explains them and fixes
them where a fix is safe. Analysis results are cached by the fingerprints of everything they
depend on, so most answers are lookups and a change costs time in proportion to what it
touches.

**Status:** early alpha. The engine and the Go, Python, JavaScript, TypeScript, Java and C
packs work end to end, in the terminal, in editors and for coding agents, with 1183 rules so
far. Other languages and most rules are still to come. Expect commands, rule ids and output
formats to change between alpha releases.

## This package

The package runs the `tx0` binary from a platform package that npm installs with it; there is
no JavaScript API. After installing, `npx tx0` and npm scripts find it; `npx @tx0/cli` runs
it without installing:

```
npm install --save-dev @tx0/cli
npx tx0 check
```

There are platform packages for Linux on x86_64 and arm64 (linked statically, so they work
with glibc and musl), for macOS on x86_64 and Apple silicon, and for Windows on x86_64 and
arm64. Pre-releases are published under their own tag, such as `@tx0/cli@alpha`. On other
platforms, build tx0 from source as described in the
[repository](https://github.com/tx0io/tx0#installation).

## Quick start

```
tx0 init                        # write a commented tx0.toml (optional)
tx0 check                       # check the tree in the current directory
tx0 check --changed             # only findings that are new in uncommitted changes
tx0 check --since main          # only findings that are new since main
tx0 check --format sarif        # for code scanning services; also json and agent
tx0 fix                         # apply the fixes that keep behavior; --unsafe for the rest
tx0 explain tx0/go:self-assignment
tx0 help                        # every command and option
```

The exit code is 0 when the gate passes, 1 when the reported findings fail it, 2 for a usage
or configuration error and 3 when tx0 could not run.

## Editors and coding agents

- `tx0 lsp` is a language server. It checks open files from the editor's buffer as you type
  and offers fixes as quick fixes.
- `tx0 mcp` is a tool server for coding agents over the Model Context Protocol. For Claude
  Code, for example: `claude mcp add tx0 -- tx0 mcp`.
- `tx0 hook` is meant for the post-edit hooks of coding agents. It reports what is new in
  the edited files on standard error and exits with 2.
- `tx0 init --agents` prints configuration for common agent clients.

## Links

- Website: https://tx0.io
- Source, rules and changelog: https://github.com/tx0io/tx0

## License

tx0 is licensed under either of the MIT license or the Apache License, Version 2.0, at your
option. Both license texts are included in this package.
