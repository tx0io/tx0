# Coding agents

tx0 runs in the edit loop of coding agents: a hook after every edit, a tool server for the
agent to call, and a section in AGENTS.md that tells the agent how to read the findings.

## Setup

```
tx0 init --agents
```

finds the agents installed on the machine or configured in the project and writes their
configuration. It is `tx0 setup` limited to the coding agents, so `tx0 setup --undo` takes
it back; [setup.md](setup.md) describes setup. `--client NAME` (repeatable) names the agents
instead, `--dry-run` shows the changes as a diff and writes nothing, and `--user` also
changes files outside the repository, which are otherwise only listed. A second run changes
nothing. Existing settings are kept: JSON entries are inserted as text, so comments and
layout stay, an entry that exists is left as it is, hook entries are added only when no
entry runs the same `tx0` command, TOML tables and YAML keys are added only when missing,
and the Markdown section between `<!-- tx0:begin -->` and `<!-- tx0:end -->` replaces its
earlier version. A file that cannot be read is not changed; tx0 prints what to add by hand.

| Client | `--client` | Files |
|---|---|---|
| Claude Code | `claude` | `.claude/settings.json` (hooks before and after edits and shell commands), `.mcp.json`, `.claude/skills/tx0/SKILL.md`, `CLAUDE.md` (unless it points to AGENTS.md) |
| Codex CLI | `codex` | `~/.codex/config.toml` (with `--user`) |
| Cursor | `cursor` | `.cursor/mcp.json`, `.cursor/rules/tx0.mdc` |
| Gemini CLI | `gemini` | `.gemini/settings.json` (tool server, hooks before and after edits and shell commands, AGENTS.md as context) |
| GitHub Copilot agent mode in VS Code | `copilot` | `.vscode/mcp.json`, `.github/copilot-instructions.md` |
| Cline | `cline` | `.clinerules/tx0.md`, Cline's `cline_mcp_settings.json` (with `--user`) |
| Windsurf | `windsurf` | `.windsurf/rules/tx0.md`, `~/.codeium/windsurf/mcp_config.json` (with `--user`) |
| Zed | `zed` | `.zed/settings.json` |
| Aider | `aider` | `.aider.conf.yml` (`tx0 hook` as the linter after each edit, AGENTS.md read) |

Every run also writes the tx0 section of `AGENTS.md`.

## The hook

`tx0 hook` runs after an edit. It takes the edited paths from the hook's JSON on standard
input (`tool_input.file_path` and similar keys, relative to `cwd`) or from its arguments,
checks those files, and reports what the agent introduced:

```
tx0: 1 new problem (1 warning) in 1 file; 2 found before your changes, not shown
api/order.go
  WQ9WMD91C 14:2 warning tx0/go:self-assignment `total` is assigned to itself
    14 | 	total = total
       | 	^^^^^
    why: an assignment of a value to itself has no effect
    fix (safe): remove the assignment
    @@ -14 +13,0 @@
    -	total = total
next: tx0 fix --finding ID | tx0 explain ID | tx0 suppress ID --reason TEXT
```

- Exit 2 with the report on standard error: findings that block. Claude Code and Gemini CLI
  feed this back to the model.
- Exit 0 with nothing printed: nothing new.
- Exit 0 with context: hints, findings the edit fixed (`fixed 1: N0DN4HNAR`), and notes: a
  file that does not parse any more (`a.ts does not parse: syntax error at line 5; findings
  after it may be missing`), a file that could not be read or is not UTF-8, and a
  `tx0.toml` that keeps tx0 from checking (`tx0 is not checking: tx0.toml: ...`). The
  context is `hookSpecificOutput.additionalContext` on standard output when the input named
  its `hook_event_name` (Claude Code, Gemini CLI), else text. With findings that block, the
  same lines are part of the report.
- Exit 1 with a message: tx0 could not run (input that is not JSON). The agent is not
  blocked.

`tx0 hook --before` never fails: what goes wrong shows in the hook after the edit. It also
works for a file in directories the edit creates. Files outside the project the agent works
in (its `cwd`) and outside every other repository or tree with a `tx0.toml` are left alone,
and so are symbolic links, which `tx0 check` does not follow either.

Options: `--block high|medium|low` is the least certainty that blocks (high by default),
`--budget N` the tokens the report may take (1500 by default), `--before` notes the files
before an edit instead of reporting, `--shell` marks the hooks around shell commands.

### Shell commands

Agents also change files with shell commands (`sed`, scripts, formatters). For Claude Code
and Gemini CLI setup adds a hook before and after the shell tool (`Bash`,
`run_shell_command`) that runs `tx0 hook --shell --before` and `tx0 hook --shell`. The hook
before notes when the command starts, in the session, by `tool_use_id`; it reads nothing
else. The hook after asks git for the files changed since the last commit or not tracked
(two git processes that run side by side) and checks those that a pack checks and that were
written after the command started, at most 20, newest first; it names how many more there
were. Files of the session with reported findings count too, so a command that fixes one by
setting the file back is told. A command whose start was not noted, a hook without a
session, and a tree outside git are left alone. Input that names a command and no file is
taken as a shell command even without `--shell`.

### Only what the agent introduced

A session is one run of an agent, named by the `session_id` of the hook's input (Claude
Code, Gemini CLI, Codex), `conversation_id` (Cursor), `trajectory_id` (Windsurf), or
`TX0_SESSION`. For every file the session meets, tx0 keeps a base: the fingerprint of the
file's content before the agent's first edit, and the findings of that content by rule and
identity. A finding is reported when the base of its file has no finding with the same rule
and identity. Identities leave out positions and formatting, so findings that were there
before stay out of the report when the agent moves, reindents or reformats the code around
them, and a finding the agent causes on a line it did not touch, such as code made
unreachable, is reported.

The base comes from `tx0 hook --before`, which the generated configuration runs before
each edit for clients that have such a hook: it records the file as it is on disk. Without
it the base is the file at the last commit, so uncommitted changes from before the session
count as the agent's. A file that did not exist has an empty base. A file whose content is
again what its base was is not checked at all. Without a session, every hook compares with
the last commit. Bases are written once, each in a file of its own, so hooks that run side
by side never replace each other's. Sessions not used for three days are removed.

A new session, after `/clear` or in a second agent, starts from the files as they are. Its
bases count findings in changes that were not committed before it as there before, and the
hook does not report them. Once per session the hook says how many such findings the files
it checked have (`N findings in changes not committed before this session count as there
before and not reported`); `tx0 check --changed --hints --format agent` compares with the last
commit and shows them.

A file the agent creates has an empty base, with one exception: the findings that tracked
files of the same name had at the last commit count as there before, so that moving a file
by writing it anew and removing the old one reports nothing that moved with it.

The session also keeps what the hook reported in each file. When an edit makes a reported
finding go away, the hook says so (`fixed 1: N0DN4HNAR`). A hint is shown once per session;
later reports count it (`1 hint shown before, not repeated`). Findings that block are shown
until they are fixed.

The report is ranked: findings that block before hints, errors before warnings and notes,
more certain before less, then by file and line. Identical findings are shown once. Each
finding has its id, line and column, level, rule and message, the source line with a marker,
one line of why (the finding's first note, else what its rule finds) and its fix as a diff
without context when it has one. Findings are added until the budget of tokens is used (the
first is always shown); the rest are counted on one line with the command that lists them
all (`tx0 check --changed --hints --format agent --max-findings 0`). After three findings of one
rule in one file the others of that rule come after the remaining findings, and the line
for the rest names the largest groups (`77 x tx0/go:self-assignment in main.go, lines
14-92`).
Tokens are estimated as characters divided by three, which is on the safe side for ids and
code.

### Certainty

Each rule has a certainty: high, medium or low. A rule with at least 30 stored calibration
verdicts (findings on held-out code judged true or false) takes it from the lower bound of
the 95 % Wilson interval of its precision: high from 0.95, medium from 0.80, low below.
Other rules take it from their tier, because a rule enters the default tier only with
measured precision and no false positive outside tests on the corpus: default is high,
recommended medium, strict and the rest low. Problems with suppression comments are high,
findings that say tx0 failed on a file are low. The verdicts are kept in
`docs/calibration/verdicts.tsv`; so far two rules have enough of them, and the tier decides
for the others. `tx0 explain RULE` and the tool `rules_for` show each rule's
certainty and what it is based on.

The hook blocks only on findings of at least `--block` (high by default). The others are
listed under `hints` and do not send the agent back. Certainty and level are separate: the
level says how much a problem matters, the certainty how sure the rule is of it, so a
finding of level error from a rule of the tier `recommended` is a hint. `--block medium`
makes those block too.

### Security hints

The hook, the tool `check_changed` and `tx0 check --hints` run the security
packs at the tier `recommended` (all but `security/open-redirect`), with the rules that
follow input within the edited files. They report injection, unsafe deserialization, path
traversal, cross-site scripting, weak crypto and similar problems that the default tier
leaves out, and a few narrow rules of the tier `strict`, such as use after free in C, a JSON
Web Token decoded without a check, or a NoSQL filter taken from the request. These rules have certainty medium, so their findings are hints. `tx0 check`
without `--hints` does not run them in any format, so `--format agent` and `--format json`
report the same findings and the gate counts those; CI is not affected. Where `tx0.toml` sets a profile or a tier other
than `default`, the configuration decides alone. `[hook] security-hints = false` turns them
off (see [configuration](configuration.md#security-hints-in-the-checks-of-an-agent)).

### Latency

The hook looks only at the named files: it does not walk the tree or refresh the index, it
checks one file on the calling thread without starting others, it asks git only the first
time a session meets a file without a base (or, for a file it creates, for tracked files of
the same name) and once per file for the note on changes from before the session, and a file whose content is its base again is
not checked at all. It asks a daemon for the tree when one runs (`tx0 daemon`), which has
the rules built already, and starts one in the background when none answers, unless `CI` is
set. `TX0_DAEMON=ask` uses a daemon but never starts one, `TX0_DAEMON=0` never asks one,
and `TX0_DAEMON_IDLE` sets how long a started daemon waits for requests (ten minutes by
default). When the daemon does not answer, the hook works alone with the same input. `cargo xtask bench hook DIR...` measures the hook after an edit with and
without a daemon; `cargo xtask bench` holds the hook to a budget on a repository of the
sample files.

## The tool server

`tx0 mcp` serves these tools over the Model Context Protocol. Inputs are checked against
tight schemas, results are small, and source is shown only as the line of each finding.

| Tool | What it does |
|---|---|
| `check_changed` | what the agent introduced in the files changed in the session (see below), or since the git revision `since`; ranked, within `budget` tokens, each with its line and column, the source line and the fix as a diff; `block` sets the certainty that counts as blocking |
| `explain` | for `id`: the finding, one line of why, the corrected code as a diff when there is a fix, how to suppress it; `verbose` adds the rule's card. For `rule`: the rule's card with its certainty |
| `fix` | applies the safe fix of `id` (or `ids`) and returns the diff; an unsafe fix (which every fix of a rule outside tier `default` is) only with `unsafe: true`, otherwise `applied: false` with the ids in `needs_unsafe`; an id that names no finding is listed in `skipped` and the others are applied; `apply: false` previews |
| `suppress` | writes a suppression comment for `id` with `reason` in the syntax of the file, checked to suppress only that finding |
| `rules_for` | the rules that run on `path`, one line each with level and certainty |
| `status` | root, configuration, tier, the last check, and the session |
| `rules` | installed rules, one line each; with `path` only those that run on it (`all` adds the others); filters `tier`, `level`, `pack` and `query`; 50 per call by default, more with `offset` |
| `check_text` | as `check`, for content not saved yet; says when the content does not parse and the line of the first syntax error |
| `check`, `metrics`, `coverage`, `gate` | as before |

When a session of the server starts, it records the commit and the content of files that
were already changed then, so `check_changed` leaves out what was there before. This is not
the last commit: `tx0 check --changed`, and `changed: true` of the tools `check` and `gate`,
compare with the last commit; so does `check_changed` with `since: "HEAD"`.

Clients give the server no session id, and they start a new server after a reconnect
(`/mcp`), a crash or a restart while the agent's work goes on. So the session belongs to
the tree, not to one server process: a server that starts takes up the session of the
servers before it when one of them was used within the last 12 hours (each tool call
counts), and starts a new session otherwise. The name of the session is kept in the cache,
beside the tree's index. Servers of one tree that run at the same time share the session.
After a break of more than 12 hours a new session starts, and changes not yet committed
count as there before.
