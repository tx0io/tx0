<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/tx0-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/tx0-light.svg">
    <img alt="tx0" src="assets/tx0-light.svg" width="144">
  </picture>
</p>

<p align="center">
  An extremely fast static analyzer, written in Rust.<br>
  Built to answer within milliseconds and to give the same answer every time.
</p>

<p align="center">
  <a href="#license"><img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-1f2de6"></a>
</p>

<p align="center">
  <a href="docs/rules.md">Rules</a> &middot;
  <a href="ARCHITECTURE.md">Architecture</a> &middot;
  <a href="CONTRIBUTING.md">Contributing</a> &middot;
  <a href="CHANGELOG.md">Changelog</a>
</p>

tx0 is meant to run all the time: in the editor on every edit, in the hooks of coding agents
after every change, and in CI. It finds bugs and security problems, explains them and fixes
them where a fix is safe. Analysis results are cached by the fingerprints of everything they
depend on, so most answers are lookups and a change costs time in proportion to what it
touches.

**Status:** early. The engine and the Go, Python, JavaScript, TypeScript, Java, C, C++, PHP,
Rust, C#, Kotlin, SQL, HTML, CSS and XML packs work end to end, in the terminal, in editors
and for coding agents, with 4394 rules so far. Other languages and many rules are still to come.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/speed-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/speed-light.svg">
    <img alt="Bar chart of tx0 check times. Go, 6 421 files: 0.27 s cold, 0.04 s warm. Go with vendored code, 18 318 files: 0.73 s cold, 0.11 s warm. Python, about 21 000 files: 1.06 s cold, 0.16 s warm. Python, 13 projects with about 43 000 files: 3.2 s cold, 0.56 s warm." src="assets/speed-light.svg" width="760">
  </picture>
</p>

<p align="center">
  <i>tx0 check on real trees, first run and run without changes. <a href="#speed">How this was measured</a>.</i>
</p>

## Highlights

- Results are cached by fingerprint, so a second run reads only the files that changed and
  recomputes only what depends on them.
- The same inputs give byte-identical output on every machine, with any number of threads
  and in any order of edits.
- A rule is enabled by default only after its findings on real projects, written by other
  people, have been reviewed and the false ones removed.
- Findings come with an explanation and, where one exists, a fix that keeps behaviour.
- `--changed` and `--since main` report only what is new, compared by rule and identity
  rather than by line, so moved or reformatted code stays quiet.
- One binary serves the terminal, [editors and coding agents](#editors-and-coding-agents)
  (a language server, a Model Context Protocol server and a post-edit hook), and CI with
  SARIF, JSON and exit codes.
- Go, Python, JavaScript, TypeScript (with JSX), Java, C, PHP, Rust, C# and Kotlin, each
  with its own parser in this repository. The rules are listed in
  [docs/rules.md](docs/rules.md).
- Optional configuration in one `tx0.toml`, with mistakes reported by line.

## What it looks like

`tx0 check` on a small sample project with eight files in six languages:

```
$ tx0 check
warning[tx0/go:self-assignment]: `total` is assigned to itself
  --> api/order.go:14:2  WQ9WMD91C
   |
14 |     total = total
   |     ^^^^^
   |
   = note: an assignment of a value to itself has no effect

warning[tx0/go:lost-cancel]: the cancel function of `context.WithTimeout` is discarded
  --> api/order.go:19:11  7778HC4RC
   |
19 |     ctx, _ = context.WithTimeout(ctx, 2*time.Second)
   |              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = note: call it when the work is done, usually with `defer`, to release the context

warning[tx0/python:duplicate-condition]: `status == 429` is tested earlier in this chain, so this branch never runs
 --> jobs/retry.py:6:10  74RVF0NHX
  |
6 |     elif status == 429:
  |          ^^^^^^^^^^^^^
2 |     if status == 429:
  |        ^^^^^^^^^^^^^ first tested here

3 findings in 2 files; 8 files checked, 0 from the cache, 0 findings suppressed
```

A second run without changes ends with `8 files checked, 8 from the cache`.

That is the output in a pipe, in CI (with `CI` set) and with `TERM=dumb`; there, a run
that takes longer than a few seconds also prints a plain line of progress on standard error
every few seconds. In a terminal, `tx0 check` shows one line of progress on standard error
while it runs (the step it is in, files done of all with the rate and the time left, the
file that takes long if one does) and clears it before the report. `--quiet` turns progress
off; the hook for coding agents never shows any.
The report groups the findings under a header per file, in color, shows fixes as the lines
they change, and ends with the counts by level and area and the time the check took:

```
$ tx0 check
api/order.go  2 findings
 ▲ warning  `total` is assigned to itself  tx0/go:self-assignment
    ╭─ 14:2  WQ9WMD91C
 14 │     total = total
    │     ^^^^^
    · note: an assignment of a value to itself has no effect
 ▲ warning  the cancel function of `context.WithTimeout` is discarded  tx0/go:lost-cancel
    ╭─ 19:11  7778HC4RC
 19 │     ctx, _ = context.WithTimeout(ctx, 2*time.Second)
    │              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    · note: call it when the work is done, usually with `defer`, to release the context

jobs/retry.py
 ▲ warning  `status == 429` is tested earlier in this chain, so this branch never runs
    tx0/python:duplicate-condition
    ╭─ 6:10  74RVF0NHX
  6 │     elif status == 429:
    │          ^^^^^^^^^^^^^
  2 │     if status == 429:
    │        ^^^^^^^^^^^^^ first tested here

▲ 3 warnings  in 2 files  bug 3
8 files checked in TIMING, 8 from the cache
hint: no tx0.toml here, so the default rules run; `tx0 init` writes one to change them
```

`NO_COLOR` turns the colors off, `CLICOLOR_FORCE` turns them on in a pipe, and
`--color auto|always|never` decides over both. In terminals that show hyperlinks, paths link
to their files. The JSON, SARIF and agent formats are the same everywhere. `tx0 fix` and
`tx0 baseline` show the same line of progress, as do the other commands that can take a
while, and `tx0 fix --diff` colors the diff in a
terminal.

## Installation

Each release is built for Linux (x86_64 and aarch64, linked statically), macOS (x86_64 and
Apple silicon) and Windows (x86_64 and ARM64). Each of these installs or runs it:

```
curl -LsSf https://tx0.io/install.sh | sh                 # macOS and Linux
powershell -c "irm https://tx0.io/install.ps1 | iex"      # Windows
cargo install --git https://github.com/tx0io/tx0 tx0 --locked
```

The install scripts download the archive for your system from tx0.io and put `tx0` into
`~/.local/bin` after checking its SHA-256 sum. The archives, their sums and their build
provenance are also attached to each [release](https://github.com/tx0io/tx0/releases).

To build from source, with a Rust toolchain installed through [rustup](https://rustup.rs),
run `cargo install --path crates/cli` in a checkout of this repository. The repository pins
its Rust version in [rust-toolchain.toml](rust-toolchain.toml), and rustup installs it on
the first build.

### Uninstalling

In a repository you set up with `tx0 setup`, `tx0 setup --undo` takes back what it wrote.
Then remove tx0 the way you installed it:

```
rm ~/.local/bin/tx0                         # install.sh
Remove-Item ~\.local\bin\tx0.exe            # install.ps1
npm uninstall -g @tx0/cli
pip uninstall tx0
cargo uninstall tx0
docker rmi ghcr.io/tx0io/tx0
```

Outside your repositories tx0 keeps only its cache and, once you log in for `tx0 push`, a
configuration directory. Delete them too to leave nothing behind:

| System | Cache | Configuration |
|---|---|---|
| Linux | `~/.cache/tx0` (`$XDG_CACHE_HOME/tx0` if set) | `~/.config/tx0` (`$XDG_CONFIG_HOME/tx0` if set) |
| macOS | `~/Library/Caches/tx0` | `~/Library/Application Support/tx0` |
| Windows | `%USERPROFILE%\.cache\tx0` | `%APPDATA%\tx0` |

`TX0_CACHE` and `TX0_CONFIG_DIR` move them elsewhere.

## Get started

In a repository:

```
tx0 setup
```

It finds the languages, the git host and CI, the coding agents, editors and pre-commit
tools in use, shows the files it will write and writes them once you confirm: tool server
and hook entries for each agent, a Claude Code skill, a section in AGENTS.md, a CI
workflow with code scanning, a pre-commit entry and editor configuration. Existing files
are extended, never replaced. `tx0 doctor` checks the result and `tx0 setup --undo` takes
it back; [docs/setup.md](docs/setup.md) lists what is written where.

## Commands

```
tx0 setup                       # set tx0 up for agents, CI, pre-commit and editors
tx0 doctor                      # check that the setup works
tx0 init                        # write a commented tx0.toml (optional)
tx0 check                       # check the tree in the current directory
tx0 check src/server            # check part of it, with the tree's tx0.toml
tx0 check --changed             # only findings that are new in uncommitted changes
tx0 check --since main          # only findings that are new since main
tx0 check --format sarif        # for code scanning services; also agent, json (JSON lines)
tx0 fix                         # apply the safe fixes (rules of tier default); --unsafe for the rest
tx0 fix --dry-run --diff        # show them as a diff instead
tx0 explain tx0/go:self-assignment
tx0 rules --path src/main.go    # the rules that run on a file
tx0 ui                          # browse and act on the findings in the terminal
tx0 metrics                     # lines, complexity, nesting and duplicated code
tx0 coverage --since main       # line coverage from test reports, also of new lines
tx0 gate --since origin/main    # conditions on new code and the whole tree, for CI
tx0 help                        # every command and option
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
same finding in several files gets a longer id that includes the file, such as
`MB6FV575A4C5` (in rare cases a few symbols more), and that longer id changes when the file
is renamed. It starts with the first 8 symbols of the shared id (the 9th of the shared id is
its check symbol) and names the finding in every report, also where the report shows the
shared id. A check of some files, such as a hook after an edit, shows the longer id when the
last check of the tree found a copy elsewhere. The shared id names all copies, so commands
refuse it and list them.

The JSON output and the reports `tx0 push` sends give each finding's full identity with
`identity_version`, now 1. Flagged code longer than 4 KiB counts by its first and last 2 KiB
and its length. A future change of how identities are computed raises the version, and tx0
then gives both identities for at least one release, so baselines and servers can move over.

A finding counts as new when its file changed and the same finding, compared by rule and
identity rather than by line, was not there before. Code that was moved or reformatted keeps
its old findings out of the report; a change that makes old code unreachable shows up.
`--new` compares with a baseline written by `tx0 baseline`, and `--delta` with the previous
check, listing what is new and what was fixed.

Results are cached per file, so a second run only looks at what changed. The exit code is 0
when the gate passes, 1 when the reported findings fail it, 2 for a usage or configuration
error and 3 when tx0 could not run. Without a gate, any finding fails it.

## Editors and coding agents

- `tx0 lsp` is a language server. It checks open files from the editor's buffer as you type
  and offers fixes as quick fixes.
- `tx0 mcp` is a tool server for coding agents, speaking the Model Context Protocol over
  standard input and output, with the tools `check_changed` (what the agent introduced in
  this session), `explain`, `fix`, `suppress`, `rules_for`, `status`, `check`, `check_text`
  (for content not saved yet), `rules` and the read-only `metrics`, `coverage` and `gate`.
  Results come as structured content and as text in the agent format.
- `tx0 hook` is meant for the hooks of coding agents. After an edit it checks the edited
  files and reports what the agent introduced in its session, compared with the files as
  they were before its first edit of them. Findings of high certainty go to standard error
  with exit code 2, which Claude Code and Gemini CLI feed back to the model; less certain
  ones are hints that do not block. The report stays within a budget of tokens.
- `tx0 setup` configures the coding agents it finds: Claude Code, Codex CLI, Cursor,
  Gemini CLI, GitHub Copilot in VS Code, Cline, Windsurf, Zed and Aider, with hooks where
  the client has them, the tool server, and a section of AGENTS.md that says how to use the
  findings, and also CI, pre-commit tools and editors. `tx0 init --agents` does it for the
  agents only. [docs/agents.md](docs/agents.md) and [docs/setup.md](docs/setup.md) have the
  details.
- `tx0 check --format agent` writes a compact report for coding agents: a summary line with
  the gate first, then findings grouped by file, each with its id, the source line and its
  fix as a diff. It shows at most 50 findings unless told otherwise, and says how many it
  left out.
- `tx0 check --format json` writes JSON lines (NDJSON): one object per line, each with a
  `type`. `finding` lines have `id`, `rule`, `severity`, `path`, `message`, `identity`,
  `identity_version`, `range` (`start_offset`, `end_offset`, `start_line`, `start_column`,
  `end_line`, `end_column`; lines and columns from 1, columns in bytes), `labels`,
  `notes`, `fix` (null or `description`, `applicability` and `edits`) and, with `--delta`,
  `status`. With `--delta`, `fixed` lines name the findings that went away (`id`, `rule`,
  `path`, `message`, `line`, `column`). `note` lines say why a file was left out (`note`,
  and `path` when it is about one file). Every format reports the same findings.
- `tx0 watch` keeps the findings of a tree current from change notifications (Linux for
  now). In a terminal it adds a line for each change with the findings that came (`+`) and
  went (`-`), above a status line with the keys: `r` checks everything again, `f` applies
  the safe fixes, `o` opens the latest finding in `$EDITOR`, `u` switches to `tx0 ui`, `c`
  clears the screen and `q` quits. `tx0 watch --live` shows all current findings on the
  whole screen instead. In a pipe it prints each change to the index and the time it took.
  It uses no CPU while nothing changes.

The same sample in the agent format:

```
$ tx0 check --format agent
tx0: 3 findings (3 warnings) in 2 files; gate failed: findings 3 > 0
api/order.go
  WQ9WMD91C 14:2 warning tx0/go:self-assignment `total` is assigned to itself
    14 | 	total = total
       | 	^^^^^
    note: an assignment of a value to itself has no effect
  7778HC4RC 19:11 warning tx0/go:lost-cancel the cancel function of `context.WithTimeout` is discarded
    19 | 	ctx, _ = context.WithTimeout(ctx, 2*time.Second)
       | 	         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    note: call it when the work is done, usually with `defer`, to release the context
jobs/retry.py
  74RVF0NHX 6:10 warning tx0/python:duplicate-condition `status == 429` is tested earlier in this chain, so this branch never runs
    6 |     elif status == 429:
      |          ^^^^^^^^^^^^^
    see 2:8: first tested here
next: tx0 explain ID | tx0 suppress ID --reason TEXT
```

The hooks for Claude Code that `tx0 init --agents` writes to `.claude/settings.json`: one
notes the files before an edit, the other reports what the edit introduced.

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Edit|MultiEdit|Write|NotebookEdit",
        "hooks": [{ "type": "command", "command": "tx0 hook --before" }]
      }
    ],
    "PostToolUse": [
      {
        "matcher": "Edit|MultiEdit|Write|NotebookEdit",
        "hooks": [{ "type": "command", "command": "tx0 hook" }]
      }
    ]
  }
}
```

## In the terminal

`tx0 ui` shows the findings of a tree in the terminal and lets you act on them without
leaving it. It opens on an overview: the findings counted by area (security, reliability,
maintainability and performance) and by level, how many are new since the baseline, how
many have a fix, and the rules and files with the most findings.

```
 tx0  shop tier strict  · ▲ 3  3 findings in 2 files · 1 new                             ● watching
 <enter> open <tab> pane   <F> fixable  <t> tier     <g> go to    <r> recheck  <q> quit
 <1-4> area   <d> new only <L> level    <:> command  <,> settings <?> help
╭ ● Security ───────────╮╭ ● Reliability ────────╮╭ ● Maintainability ────╮╭ ● Performance ────────╮
│ 0  nothing found      ││ 1                     ││ 2  +1 new             ││ 0  nothing found      │
│                       ││ ▲ 1                   ││ ▲ 2                   ││                       │
│ ░░░░░░░░░░░░░░░░  0%  ││ ██████░░░░░░░░░░ 33%  ││ ███████████░░░░░ 66%  ││ ░░░░░░░░░░░░░░░░  0%  │
│                       ││                       ││ 2 with a fix          ││                       │
╰ enter opens ─────── 1 ╯╰──────────────────── 2 ╯╰──────────────────── 3 ╯╰──────────────────── 4 ╯
╭ Since the baseline ──────────────────────────────────────────────────────────────────────────────╮
│ 1 new · 2 known  ████████░░░░░░░░░░░░░░░░   ✓ 1 safe fixes, 1 that need a look                   │
│ Total over the checks of this session ▅  steady                                                  │
╰──────────────────────────────────────────────────────────────────────────────────────────────────╯
╭ Top rules of 3 ────────────────────────────────╮╭ Top files of 2 ────────────────────────────────╮
│ ▲      1 go:self-assignment          █████████ ││ ▲      2 p.go                        █████████ │
│ ▲      1 go:redundant-break          █████████ ││ ▲      1 main.go                     █████░░░░ │
│ ▲      1 go:bool-literal-comparison  █████████ ││                                                │
│                                                ││                                                │
│                                                ││                                                │
╰────────────────────────────────────────────────╯╰────────────────────────────────────────────────╯
 Overview
```

Enter opens an area, then a rule, a file and a finding; Esc goes back one level, and the
line at the bottom shows where you are. Lists show the code of the selected finding beside
them. A finding opens in its file, colored by tx0's own parsers, with the span underlined,
the message below the line and the fix as a diff. `f` applies the fix, and one that may
change behaviour shows its diff and asks first. `s` writes a suppression comment with the
reason you type, `e` opens the file in `$EDITOR` at the line, and `a` lists every action,
such as turning the rule off for the file, its directory or the project.

```
 tx0  shop tier strict  · ▲ 3  3 findings in 2 files · 1 new                             ● watching
 <esc> back           <f> apply fix        <e> editor           <?> help
 <n N> next, previous <s> suppress         <a> actions          <q> quit
╭ p.go  1 of 2 in the file ────────────────────────────────────╮╭ Rule ────────────────────────────╮
│  1 │ package p                                               ││ Redundant break                  │
│  2 │                                                         ││ go:redundant-break ·             │
│  3 │ func f(x int, ok bool) int {                            ││ Maintainability · tier strict ·  │
│  4 │     switch x {                                          ││ warning                          │
│  5 │     case 1:                                             ││                                  │
│  6 │         x++                                             ││ What it finds                    │
│  7 ▲         break                                           ││ A `break` ends a case that would │
│    │         ^^^^^ ▲ this `break` is redundant: a case ends b││ end anyway.                      │
│    │ fix (safe): remove the `break`                          ││                                  │
│    -         break                                           ││ Why it matters                   │
│  8 │     }                                                   ││ A matter of consistent style;    │
│  9 ▲     if ok == true {   ▲ the comparison with `true` can b││ the code works either way. Some  │
│ 10 │         return 1                                        ││ teams turn this check off.       │
│ 11 │     }                                                   ││                                  │
│ 12 │     return x                                            ││ style                            │
│ 13 │ }                                                       ││                                  │
│ 14 │                                                         ││ This finding                     │
│                                                              ││ ▲ Warning · id CHSTR2TCF         │
│                                                              ││ Safe automatic fix: it does not  │
│                                                              ││ change what the code does.       │
╰──────────────────────────────────────────────────────────────╯╰──────────────────────────────────╯
 Overview › Maintainability › p.go › p.go:7
```

The bar at the top lists the keys that work where you are, and a click on one does the
same. `:` takes a command by name and completes it with Tab: `:security`,
`:rule go:self-assignment`, `:file src/db.go`, `:new`, `:fixable`, `:settings`. `/` filters
the list in view as you type, `g` shows where it can go, and `?` lists every key.

`,` opens the settings: every setting of `tx0.toml` with its value, where the value comes
from and what it does, and the catalogue of rules with their levels and parameters. A
change is shown as a diff of `tx0.toml` and written after a yes, with comments and
formatting kept, and the tree is checked again at once.

The view follows the files. After a save, only the changed file is checked again, its
findings replace the old ones, the selection stays where it was, and new findings are
marked. A change of `tx0.toml` or of the baseline is read at once, and `r` reads both
again. Where the system cannot watch the files, `tx0 ui` looks for changes every 2 seconds
and says so in the header. Long lists stay quick: only the visible rows are drawn, and a
filter over many findings is applied a few milliseconds at a time between frames.

| Key | Does |
|---|---|
| `enter`, `esc` | open; back one level |
| `j` `k`, `n` `N` | next and previous row; next and previous finding in the file |
| `:`, `/`, `g` | a command; filter the list; go to an area, all rules, files or findings |
| `f`, `s`, `e`, `y`, `a` | fix; suppress with a reason; open in `$EDITOR`; copy the id; all actions |
| `d`, `F`, `L`, `x` | new findings only; findings with a fix only; lowest level shown; clear the filters |
| `o` | group the list by rule, file, area, language, level, tier, or new and known |
| `t`, `r`, `,` | next tier for this session; check again; the settings |
| `?`, `q` | all keys; quit |

The mouse selects, opens with a second click, scrolls the pane under it, follows the crumbs
and drags the line between a list and its code; Shift-drag selects text. Colors use 24-bit,
256 or 16 colors as the terminal supports, none with `NO_COLOR`, on a light or dark ground
as the terminal reports it, and lines and signs fall back to ASCII where the locale is not
UTF-8. `tx0 ui --help` lists the options.

## Configuration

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

[gate.new]                    # for tx0 gate: conditions on new code
coverage = 80
```

Mistakes in it are reported with their line and, for likely typos, the name that was meant.
Each tier includes the ones before it. Without a `tx0.toml`, the `default` tier runs.

| Tier | Rules | What it adds |
|---|---|---|
| `default` | 1093 | Bugs with measured precision |
| `recommended` | +1560 | Likely bugs, resource and performance problems |
| `strict` | +1414 | Code that can be written more plainly |
| `all` | 4394 | Every rule, with 327 that only this tier adds |

The rules, their tiers and what each finds are listed in [docs/rules.md](docs/rules.md).

Every rule is also in a pack, a topic such as `security/injection` or `style/naming`, and
has a depth: `fast` reads one file, `project` the declarations across files, `deep` follows
values across functions and files. `[packs]`, `[depth]` and profiles choose by them:

```toml
[packs]
security = "all"
style = "off"
"reliability/null-safety" = { tier = "strict", depth = "project" }
```

`tx0 packs` lists the packs; [docs/configuration.md](docs/configuration.md) describes how
the choices combine and [docs/packs.md](docs/packs.md) counts the rules of each pack.

### Update check

Checks never leave your machine: tx0 analyses your code locally, and findings go to a
server only when you run `tx0 push` or `tx0 check --push`. Commands you run in a terminal
(`tx0 check`, `tx0 ui`, `tx0 watch` and a few others) look for a new version of tx0 once
a day. They fetch `https://tx0.io/latest.json` in the background with the user agent
`tx0/<version>` as the only detail sent, and print one line when a newer release exists.
Hooks, the editor and agent servers, the daemon, JSON and SARIF output, pipes and CI do
not look. To turn it off, set `update_check = false` in `tx0.toml` (of the project, or in
`~/.config/tx0/tx0.toml` for every project) or `TX0_NO_UPDATE_CHECK=1`. `DO_NOT_TRACK=1`
turns it off as well.

### Suppressions

```go
// tx0: ignore[tx0/go:identical-operands] reason="kept to test the compiler" until=2027-03-01
if x <= x {
```

A suppression needs a reason. One that has expired or no longer matches anything is
reported itself. It is written in the comment syntax of the file: `-- tx0: ...` in SQL,
`/* tx0: ... */` in CSS, `<!-- tx0: ... -->` in HTML and XML, `{/* tx0: ... */}` between
JSX elements. One comment can name several rules, `ignore[a, b]`, and suppresses only the
rules it names. `tx0 suppress ID --reason "..."` writes the comment for a finding.
Attributes and comments of other tools, such as `#[allow(...)]` in Rust or `# noqa` in
Python, do not apply to tx0 rules; write `// tx0: ignore[...]` or `# tx0: ignore[...]`.
A finding inside a string over several lines, such as a raw string, is suppressed by a
comment for the line the string starts on, one in a start tag over several lines or a
`#define` with continued lines by a comment before it. Helm templates take
`{{- /* tx0: ... */}}` and Twig `{# tx0: ... #}`. In files whose comment syntax tx0
does not know, such as JSON, CSV, plain text or MDX, `tx0 suppress` writes nothing and
names an `[[overrides]]` entry for `tx0.toml` instead.

## Metrics

`tx0 metrics` reports lines of code, comment lines, complexity, a nesting-weighted
complexity, length and parameters of every function, with totals, in a human or a JSON
format. The measures are taken in the same pass as the rules and cached with them.
[docs/metrics.md](docs/metrics.md) defines each measure.

The same report lists duplicated code, found by comparing normalized tokens across the
tree. With a `[duplicates]` table in `tx0.toml`, `tx0 check` also reports each copy as a
finding; [docs/duplication.md](docs/duplication.md) describes the search.

`tx0 coverage` reads line coverage from lcov, Cobertura and JaCoCo reports, maps their
paths to the files of the tree and shows the coverage of the lines changed since a
revision ([docs/coverage.md](docs/coverage.md)).

`tx0 gate` evaluates conditions from `tx0.toml` on new code and on the whole tree: findings
by level, duplication, function complexity and coverage. It exits with 1 when one fails
and works in CI with `--since origin/main`; [docs/gate.md](docs/gate.md) lists the
conditions.

## Speed

[ARCHITECTURE.md](ARCHITECTURE.md) explains how fingerprints let tx0 skip unchanged files
and results.

On the Linux kernel (97 000 files), `tx0 watch` brings its index up to date within half a
millisecond of a change, and a cold scan takes about half a second on a laptop.

The chart above shows `tx0 check` with a release build and a fresh cache, measured on 26 and
27 November 2026. Cold is the first run; warm is a second run with nothing changed.

| Tree | Files | Cold | Warm |
|---|---|---|---|
| Go, one tree | 6 421 | 0.27 s | 0.04 s |
| Go, one tree with vendored code | 18 318 | 0.73 s | 0.11 s |
| Python, one tree | about 21 000 | 1.06 s | 0.16 s |
| Python, 13 projects together | about 43 000 | 3.2 s | 0.56 s |

Go ran with the default configuration, then 16 rules, on a ThinkPad T14s (Ryzen 7 PRO
4750U) with other builds running; Python ran with tier `all`. Times will change as rules
are added.
On the same kernel tree with tier `all` (152 382 findings in 25 679 files), the median
time from a key in `tx0 ui` to the frame that shows it was 9 to 12 ms, measured through a
pseudo-terminal from a release build while the machine ran other builds at a load average
of 70 to 90 on 16 threads; under that load the 95th percentile was 40 to 100 ms. Turning a
filter on or off recounts every finding and is the slowest key. Filtering all findings as
you type runs a few milliseconds at a time between frames. While nothing happens, it
writes nothing and uses no processor time. The process peaked at 424 MiB.
`tx0 --timings ui` prints these numbers, and the slowest keys, for your own trees when it
ends.

`tx0 check --timings` prints where the time goes. `cargo xtask bench check <dir>...` measures
cold and warm `tx0 check` on your own trees, `cargo xtask bench <dir>...` measures
`tx0 status`, and `cargo xtask bench` checks the budgets of single stages on the sample
files of the repository, as CI does.

## Caching in CI

The cache lives in `TX0_CACHE` (by default `~/.cache/tx0`). An analysis is stored under a
fingerprint of what it depends on: the tx0 version, the language, the file's path relative
to the tree, its content, and the rules that run on it with their settings. No absolute
path, file time, inode or machine goes into it, so a cache made on one machine or checkout
path works on any other. The analyses are in `store/`: a few large segment files of up to
64 MiB, sorted index files and read marks. `roots/` holds the file index of each checkout,
which says which files changed without reading them. It is cheap to rebuild and may be left
out: in a fresh clone every file time is new, so tx0 reads and fingerprints each file once,
finds its analysis by content, and analyses nothing that is already in the store.

The cache is kept within `TX0_CACHE_BUDGET`. Without it the budget is `20G`, or half of the
space still free on the cache's disk if that is less (at least 512 MiB); a budget set with
`TX0_CACHE_BUDGET` or `--budget` is used as it is. The state per
checkout in `roots/` is kept within a quarter of the budget: once a day a command removes
the checkouts not used for 30 days, those last used by another tx0 version and not for 7
days, and then the least recently used, other versions first. A checkout that a running tx0
uses, or that was used within the hour, is never removed, and files of an interrupted write
are removed once no process writes them. `tx0 cache prune [--budget SIZE]` shrinks it all
now and keeps what recent runs read; `tx0 cache stats` shows its size. A cache
directory that cannot be written is only read, and a missing one is ignored; tx0 never
writes into the checkout instead. `--no-cache` analyses every file again.

`tx0 cache export FILE` writes every analysis of the store to one file, and
`tx0 cache import FILE` adds those of such a file to the store, for caches that travel as
artifacts or between machines without a shared directory. `-` exports to standard output.
An imported file is checked as a whole before anything is added: a damaged or truncated
file, one of another tx0 version, or one with objects over 256 MiB is refused, and nothing
in it is run. Importing trusts its analyses as if your own runs had made them, so import
only files that your own CI or machines exported.

The [GitHub Action](action.yml) keeps the cache on its own. It restores the newest cache of
the same tx0 version and `tx0.toml`, falling back to any of the same version, so a pull
request starts from the cache of the branch it targets and analyses only the files it
changed. Before saving, it prunes the cache to `cache-budget` (default `2G`). With other CI
systems, keep `$TX0_CACHE/store` between runs, keyed by the tx0 version:

```yaml
- uses: actions/cache@v4
  with:
    path: ~/.cache/tx0/store
    key: tx0-${{ runner.os }}-${{ env.TX0_VERSION }}-${{ github.run_id }}
    restore-keys: tx0-${{ runner.os }}-${{ env.TX0_VERSION }}-
- run: tx0 check
- if: always()
  run: tx0 cache prune --budget 2G
```

For GitLab CI, [packaging/gitlab/tx0.gitlab-ci.yml](packaging/gitlab/tx0.gitlab-ci.yml) is
a job to include that does the same with GitLab's cache, falling back to the default
branch's cache for a branch without one.

One input is not portable: for C files checked through `compile_commands.json`, the
compiler's arguments and directory are part of the key, and they usually hold absolute
paths. Such files are only found in the cache when the tree is checked out where the
commands were made, as it is on CI runners of one kind.

## Principles

- **Fast by design.** The budget is 100 ms for every interactive answer and 10 ms per edit
  for checks inside one file. Speed comes from not doing work: unchanged files are not read,
  unchanged results are not recomputed, and equal subtrees are not compared.
- **Reproducible.** The same inputs give byte-identical output on every machine, with any
  number of threads and in any order of edits. An incremental result always equals a
  computation from scratch, and the test suite checks this on random histories.
- **Few, precise findings.** A rule is enabled by default only after its findings on real
  projects, written by other people, have been reviewed and the false ones removed.
- **Open to extension.** Languages, rules, library models and presets are meant to become
  packages that anyone can write and publish. Today they are built into the binary.
- **Built here.** The parsers, the engine, the formats and the test harness are written in
  this repository. Outside code is limited to cryptography (reference implementations of
  primitives, and TLS) and the terminal library that `tx0 ui`
  draws with, which no other command loads ([dependencies.toml](dependencies.toml)).

## Repository layout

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
| [`tx0-cpp`](crates/lang-cpp) | C++ lexer and parser for C++23 and GNU C++, with preprocessor directives in the tree |
| [`tx0-cpp-rules`](crates/rules-cpp) | The C++ pack: files, symbols and rules |
| [`tx0-java-rules`](crates/rules-java) | The Java pack: name resolution and rules |
| [`tx0-php`](crates/lang-php) | PHP lexer and parser, including inline HTML and interpolated strings |
| [`tx0-php-rules`](crates/rules-php) | The PHP pack: variables, request input and rules |
| [`tx0-rust`](crates/lang-rust) | Rust lexer and parser, with the input of the standard macros parsed as expressions |
| [`tx0-rust-rules`](crates/rules-rust) | The Rust pack: name resolution and rules |
| [`tx0-csharp`](crates/lang-csharp) | C# lexer and parser |
| [`tx0-csharp-rules`](crates/rules-csharp) | The C# pack: symbols and rules |
| [`tx0-kotlin`](crates/lang-kotlin) | Kotlin lexer and parser |
| [`tx0-kotlin-rules`](crates/rules-kotlin) | The Kotlin pack: symbols, name resolution and rules |
| [`tx0-python-rules`](crates/rules-python) | The Python pack: parsing, name resolution and rules |
| [`tx0-ts-rules`](crates/rules-ts) | The JavaScript and TypeScript packs: name resolution and rules |
| [`tx0-sql`](crates/lang-sql) | SQL lexer and parser for several dialects |
| [`tx0-sql-rules`](crates/rules-sql) | The SQL pack: names and rules for SQL in several dialects |
| [`tx0-html`](crates/lang-html) | HTML lexer and parser |
| [`tx0-html-rules`](crates/rules-html) | The HTML pack: document facts and rules |
| [`tx0-css`](crates/lang-css) | CSS, SCSS and Less lexer and parser |
| [`tx0-css-rules`](crates/rules-css) | The CSS, SCSS and Less packs: stylesheet facts and rules |
| [`tx0-xml`](crates/lang-xml) | XML lexer and parser |
| [`tx0-xml-rules`](crates/rules-xml) | The XML pack: rules for XML and the build and configuration files written in it |
| [`tx0-secrets-rules`](crates/rules-secrets) | The secrets pack: credentials written into any text file |
| [`tx0-syntax`](crates/syntax) | Lossless syntax trees shared by all languages |
| [`tx0-ir`](crates/ir) | Function bodies as control flow graphs in SSA form, shared by all languages |
| [`tx0-dataflow`](crates/dataflow) | Dataflow analyses over the IR: constants, liveness, definite assignment, nullness; function summaries |
| [`tx0-summary`](crates/summary) | Function summaries as specs with preconditions and latent issues, in a canonical encoding with fingerprints per component |
| [`tx0-deep`](crates/deep) | Checks across calls on per-function records: values that reach a division or an index, and memory that callees free or allocate |
| [`tx0-regex`](crates/regex) | Regular expressions of the backtracking engines in one syntax tree, and the search for patterns that take super-linear time |
| [`tx0-interproc`](crates/interproc) | Runs analyses bottom-up over the call graph, in parallel and incrementally with early cutoff |
| [`tx0-sym`](crates/sym) | Hash-consed terms, persistent maps and a small solver for the symbolic layer |
| [`tx0-models`](crates/models) | Library models as rows of text, compiled into packs of summaries that are read in place |
| [`tx0-taint`](crates/taint) | Taint analysis over the IR: models, flows within functions and their composition across functions and files |
| [`tx0-format`](crates/format) | Versioned binary format for artifacts, read without copying and validated once |
| [`tx0-json`](crates/json) | Strict JSON reader and byte-stable writer |
| [`tx0-net`](crates/net) | A small HTTP/1.1 client over TLS, and the digests and signatures of reports |
| [`tx0-rpc`](crates/rpc) | JSON-RPC 2.0 messages, framed for language servers and for tool servers |
| [`tx0-toml`](crates/toml) | Strict TOML 1.0 reader with located errors, and a canonical writer |
| [`tx0-fingerprint`](crates/fingerprint) | BLAKE3 fingerprints in named domains, and a fixed encoding for hashing values |
| [`tx0-glob`](crates/glob) | Glob patterns matched against paths the way git matches ignore patterns |
| [`tx0-budget`](crates/budget) | The budget of time one file may take, enforced from inside long computations |
| [`tx0-parallel`](crates/parallel) | Work spread over threads with results in a fixed order |
| [`tx0-store`](crates/store) | Content-addressed stores: append-only segments with collection to a budget, and a plain directory layout |
| [`tx0-project`](crates/project) | Declarations of a whole project: per-file summaries, the view merged from them, and the rules that read it |
| [`tx0-index`](crates/index) | File index that reads only changed files, git-compatible ignore rules, a Merkle tree |
| [`tx0-metrics`](crates/metrics) | Measures of files and functions, and token streams for finding duplicated code |
| [`tx0-quality`](crates/quality) | Metrics, duplication, coverage and the quality gate of a tree, and their reports |
| [`tx0-coverage`](crates/coverage) | Line coverage from lcov, Cobertura and JaCoCo reports, mapped to the files of a tree |
| [`tx0-config`](crates/config) | The rule catalog, `tx0.toml`, and which rules apply to a file and why |
| [`tx0-diagnostics`](crates/diagnostics) | Findings and fixes, written for people, as JSON lines and as SARIF |
| [`tx0-tui`](crates/tui) | A terminal emulator for tests, input parsing, color detection and Unicode widths; `tx0 ui` draws with ratatui |
| [`tx0-sys`](crates/sys) | Change notifications, terminals and pseudo-terminals from the operating system; the only crate with `unsafe` |
| [`tx0-testkit`](crates/testkit) | Generated tests with shrinking to minimal cases, snapshots, replay by seed |

[ARCHITECTURE.md](ARCHITECTURE.md) describes how the parts fit together.

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) lists what a change needs,
including the rules for writing rules independently. To report a false positive, a bug or
a missing rule, open an issue. Security problems go privately to the address in
[SECURITY.md](SECURITY.md).

Building and testing:

```
cargo test
TX0_CASES=100000 cargo test --release    # more generated cases, at most 16x each default
TX0_SEED=1234 cargo test <name>          # replay one generated case
cargo xtask policy                       # repository checks
cargo xtask lint-architecture            # layers, unsafe, unwrap, shared helpers
cargo xtask docs                         # regenerate docs/rules.md
```

Generated tests shrink a failing case to a minimal one and print how to replay it.
Snapshot tests are updated with `TX0_UPDATE_SNAPSHOTS=1`.

## License

Licensed under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), at your option. Contributions are accepted under the
same terms. The crates tx0 is built with are listed, with their licenses, in
[THIRD_PARTY.md](THIRD_PARTY.md).

## Trademarks

Product names in this repository are trademarks of their owners and are used only to refer
to those products. tx0 is an independent project; it is not affiliated with, sponsored or
endorsed by any vendor named here.
