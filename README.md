# tx0

A static analyzer for many languages, built to answer within milliseconds and to give the
same answer every time.

tx0 is meant to run all the time: in the editor on every edit, in the hooks of coding agents
after every change, and in CI. It finds bugs and security problems, explains them and fixes
them where a fix is safe. Analysis results are cached by the fingerprints of everything they
depend on, so most answers are lookups and a change costs time in proportion to what it
touches.

**Status:** early. The engine and the Go, Python, JavaScript, TypeScript, Java and C packs
work end to end, in the terminal, in editors and for coding agents. Other languages and
most rules are still to come.

On the Linux kernel (97 000 files), `tx0 watch` brings its index up to date within half a
millisecond of a change, and a cold scan takes about half a second on a laptop.

## Use

```
cargo install --path crates/cli

tx0 check                       # check the tree in the current directory
tx0 check src/server            # check part of it, with the tree's tx0.toml
tx0 check --changed             # only findings that are new in uncommitted changes
tx0 check --since main          # only findings that are new since main
tx0 check --format sarif        # for code scanning services; also json and agent
tx0 fix                         # apply the fixes that keep behaviour; --unsafe for the rest
tx0 fix --dry-run --diff        # show them as a diff instead
tx0 explain tx0/go:self-assignment
tx0 rules --path src/main.go    # the rules, and whether each runs on a file
```

Every finding has a short id, such as `MB6FV575F`. It is computed from the rule, the
enclosing function or class and the flagged code, so it stays the same on every machine and
when unrelated code changes, when the code is reformatted or moved, and when its file is
renamed. Commands take it: `tx0 explain ID` shows the finding with its fix, `tx0 fix
--finding ID` applies one fix, and `tx0 suppress ID --reason "..."` writes the suppression
comment in the syntax of the file.

Ids use Crockford's base32 digits and letters, without `I`, `L`, `O` and `U`. Case and
hyphens are ignored, and `I`, `L` and `O` are read as `1`, `1` and `0`. The last symbol is a
check symbol: an id with one wrong or two swapped symbols is rejected rather than taken for
another finding. A prefix of 4 to 8 symbols works too, as long as it names one finding. The
same code with the same problem in several files gets one longer id per file, which starts
like the shared one.

A finding counts as new when its file changed and the same finding, compared by rule and
identity rather than by line, was not there before. Code that was moved or reformatted keeps
its old findings out of the report; a change that makes old code unreachable shows up.
`--new` compares with a baseline written by `tx0 baseline`, and `--delta` with the previous
check, listing what is new and what was fixed.

Results are cached per file, so a second run only looks at what changed. The exit code is 0
when the gate passes, 1 when the reported findings fail it, 2 for a usage or configuration
error and 3 when tx0 could not run. Without a gate, any finding fails it.

### Configuration

A `tx0.toml` at the root of the tree is optional:

```toml
tier = "recommended"          # default, recommended, strict or all
exclude = ["vendor/**"]

[rules]
"tx0/go:*" = "warning"
"tx0/go:unreachable-code" = "error"

[[overrides]]
paths = ["**/*_test.go"]
rules = { "tx0/go:identical-operands" = "off" }

[gate]                        # at most this many reported findings
errors = 0
warnings = 20
```

Mistakes in it are reported with their line and, for likely typos, the name that was meant.
The rules and their tiers are listed in [docs/rules.md](docs/rules.md).

### Suppressions

```go
// tx0: ignore[tx0/go:identical-operands] reason="kept to test the compiler" until=2027-03-01
if x <= x {
```

A suppression needs a reason. One that has expired or no longer matches anything is
reported itself.

### Editors and coding agents

- `tx0 lsp` is a language server. It checks open files from the editor's buffer as you type
  and offers fixes as quick fixes.
- `tx0 check --format agent` writes a compact report for coding agents: a summary line with
  the gate first, then findings grouped by file, each with its id, the source line and its
  fix as a diff. It shows at most 50 findings unless told otherwise, and says how many it
  left out.
- `tx0 mcp` is a tool server for coding agents, speaking the Model Context Protocol over
  standard input and output, with the tools `check`, `check_text` (for content not saved
  yet), `fix`, `explain`, `suppress`, `rules` and `status`. Results come as structured
  content and as text in the agent format. For Claude Code, for example:
  `claude mcp add tx0 -- tx0 mcp`.
- `tx0 hook` is meant for the post-edit hooks of coding agents. It checks the edited files,
  taken from the hook's JSON on standard input or from its arguments, and when it finds
  something new against the last commit, it prints that on standard error and exits with 2,
  which Claude Code feeds back to the model.
- `tx0 init --agents` prints configuration for several clients and a section for AGENTS.md.
- `tx0 watch` keeps the index of a tree current from change notifications.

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
| [`tx0`](crates/cli) | The command, the language server and the tool server for agents |
| [`tx0-check`](crates/check) | Checking a tree: rules per file, the cache of analyses, the report |
| [`tx0-rule`](crates/rule) | What rules and language packs implement, and how rules are tested |
| [`tx0-go-rules`](crates/rules-go) | The Go pack: parsing, name resolution and rules |
| [`tx0-go`](crates/lang-go) | Go lexer and parser |
| [`tx0-python`](crates/lang-python) | Python lexer and parser for the 3.14 grammar |
| [`tx0-ts`](crates/lang-ts) | JavaScript and TypeScript lexer and parser, including JSX |
| [`tx0-java`](crates/lang-java) | Java lexer and parser for the Java 25 grammar |
| [`tx0-c`](crates/lang-c) | C lexer and parser for C23 and GNU C, with preprocessor directives in the tree |
| [`tx0-c-preprocess`](crates/c-preprocess) | C preprocessor: the expanded tokens of a translation unit, with an expansion map back to the source |
| [`tx0-c-rules`](crates/rules-c) | The C pack: name resolution and rules |
| [`tx0-java-rules`](crates/rules-java) | The Java pack: name resolution and rules |
| [`tx0-python-rules`](crates/rules-python) | The Python pack: parsing, name resolution and rules |
| [`tx0-ts-rules`](crates/rules-ts) | The JavaScript and TypeScript packs: name resolution and rules |
| [`tx0-syntax`](crates/syntax) | Lossless syntax trees shared by all languages |
| [`tx0-ir`](crates/ir) | Function bodies as control flow graphs in SSA form, shared by all languages |
| [`tx0-dataflow`](crates/dataflow) | Dataflow analyses over the IR: constants, liveness, definite assignment, nullness; function summaries |
| [`tx0-query-reference`](crates/query-reference) | The single-threaded engine, kept as the reference the parallel one is tested against |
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
cargo xtask docs                         # regenerate docs/rules.md
```

Generated tests shrink a failing case to a minimal one and print how to replay it.
Snapshot tests are updated with `TX0_UPDATE_SNAPSHOTS=1`.

## License

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option. Contributions are accepted under the
same terms.
