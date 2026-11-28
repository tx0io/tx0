# Changelog

Notable changes to tx0 are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions will follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html) once there is a release.

## Unreleased

Nothing has been released yet. This is what exists in the repository today.

### Added

- Language packs for Go, Python, JavaScript, TypeScript (with JSX), Java and C, each with its
  own lexer and parser, name resolution and rules. The C pack includes a preprocessor that
  maps expanded tokens back to the source.
- 1183 rules in four tiers: 353 in `default`, 401 more in `recommended`, 426 more in
  `strict` and 3 more in `all`. They are listed in [docs/rules.md](docs/rules.md), which is
  generated from the rules.
- A shared syntax tree, control flow graphs in SSA form and dataflow analyses (constants,
  liveness, definite assignment, nullness, function summaries) for all languages.
- `tx0 check` with human, agent, JSON and SARIF output; `--changed`, `--since`, `--new` with
  a baseline from `tx0 baseline`, and `--delta`; filters by level and tier; a gate in
  `tx0.toml`; exit codes 0 to 3.
- Short finding ids that stay the same when unrelated code changes, used by `tx0 explain`,
  `tx0 fix --finding` and `tx0 suppress`.
- `tx0 fix` for fixes that keep behaviour, with `--unsafe`, `--dry-run` and `--diff`.
- `tx0 ui`, a terminal interface built on ratatui and crossterm. It opens on an overview of
  the findings by area (security, reliability, maintainability, performance) and level,
  with new and fixable counts and the top rules and files, and goes down to a rule, a file
  and a finding shown in its code with syntax colors, the message under the line and the
  fix as a diff; Esc goes back and the crumbs show where you are. A hint bar lists the keys
  of each view, `:` takes commands with completion, `/` filters lists as you type, `g`
  opens a which-key popup, and `?` lists every key. Fixes, suppressions with a reason,
  `$EDITOR`, and turning a rule off for a file, a directory or the project are one key or
  one menu away. Lists of a hundred thousand findings stay within a frame: only visible
  rows are drawn and long filters run in slices between frames. It follows saves, rereads
  `tx0.toml` and the baseline when they change, marks new findings, and polls every
  2 seconds where files cannot be watched. Colors adapt to dark and light terminals, 256
  and 16 colors and `NO_COLOR`, with ASCII lines where the locale is not UTF-8.
- A settings view in `tx0 ui` with every setting of `tx0.toml`, its value, where it comes
  from and what it does, and a searchable catalogue of rules with levels and parameters.
  Changes show as a diff, are checked with the configuration reader, and are written in
  place with `tx0_config::edit`, which keeps comments and formatting.
- Quality areas for rules, derived from their tags: security, then performance, then
  reliability for bugs, concurrency and resources, and maintainability for the rest.
- Suppression comments that need a reason and can expire; expired and unused suppressions
  are reported.
- `tx0.toml` with tiers, excludes, rule levels, overrides by path and a gate. Mistakes are
  reported by line, with the likely meant name for typos. `tx0 init` writes a commented
  file.
- `tx0 lsp`, a language server that checks the editor's buffer as you type and offers fixes
  as quick fixes.
- `tx0 mcp`, a Model Context Protocol server with the tools `check`, `check_text`, `fix`,
  `explain`, `suppress`, `rules` and `status`.
- `tx0 hook` for the post-edit hooks of coding agents, and `tx0 init --agents` with
  configuration for several clients and a section for AGENTS.md.
- `tx0 rules` and `tx0 explain` to list the rules and say why one runs on a file.
- `tx0 status`, `tx0 tree`, `tx0 diff` and `tx0 watch` (Linux for now) for the file index.
- An incremental engine with early cutoff, BLAKE3 fingerprints in named domains,
  content-addressed stores and a file index that reads only changed files.
- Byte-identical output for the same inputs, with any number of threads; incremental
  results are tested against computations from scratch on random histories.
- `cargo xtask policy`, `cargo xtask docs` and `cargo xtask bench` for repository checks,
  the rules reference and latency measurements.
