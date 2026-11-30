# Setup and doctor

`tx0 setup` connects tx0 to the tools around a repository: coding agents, CI, pre-commit
tools and editors. `tx0 doctor` checks that the result works.

```
tx0 setup              # show the plan, pick items, write them
tx0 setup --dry-run    # print the changes as a diff and write nothing
tx0 setup --yes        # write the plan without asking, for scripts
tx0 setup --user       # also write files outside the repository
tx0 setup --undo       # take back what setup wrote
tx0 doctor             # check binary, configuration, tool server, hook and cache
```

Running `tx0` without arguments on a terminal, in a git repository that has not been set
up, offers to run `tx0 setup`.

## What it looks for

- **Languages** of the files git tracks (or of the tree outside hidden and dependency
  directories), among those tx0 checks.
- **Git host and CI**, from the remote URL and from `.github/workflows`, `.gitlab-ci.yml`,
  `bitbucket-pipelines.yml` and `azure-pipelines.yml`.
- **Coding agents**, by their configuration directories and programs on `PATH`: Claude Code,
  Codex CLI, Cursor, Gemini CLI, GitHub Copilot in VS Code, Cline, Windsurf, Zed and Aider.
- **Editors**: Neovim, Helix, Zed and VS Code, by their configuration directories.
- **Pre-commit tools**: pre-commit, husky and lefthook, by their files in the repository.

## What it writes

Each item of the plan names the files it creates or adds to. On a terminal, the arrows (or
`j` and `k`) move, space toggles an item, Enter applies and `q` quits. `--skip ITEM` leaves
an item out by the name shown in brackets.

| Item | Files |
|---|---|
| `config` | `tx0.toml` with `exclude` for tracked `vendor/`, `third_party/` and similar directories, only when there is no `tx0.toml` and such a directory exists |
| `claude`, `codex`, `cursor`, `gemini`, `copilot`, `cline`, `windsurf`, `zed`, `aider` | the files of each coding agent, as listed in [agents.md](agents.md); for Claude Code also `.claude/skills/tx0/SKILL.md` (when to run tx0, how to read findings and ids, how to fix and suppress) |
| `agents-md` | a section in `AGENTS.md` |
| `github-actions` | `.github/workflows/tx0.yml`, using the tx0 action at this version |
| `gitlab-ci` | a `tx0` job at the end of `.gitlab-ci.yml`, with a cache per branch |
| `pre-commit`, `husky`, `lefthook` | a hook that runs `tx0 check --changed` |
| `neovim` | `plugin/tx0.lua` in the Neovim configuration (Neovim 0.11 and later) |
| `helix` | `.helix/languages.toml` with the tx0 server added to the languages of the tree |

`--client NAME` (repeatable) sets up the named agents instead of those found. Files outside
the repository (`~/.codex/config.toml`, the settings of Cline and Windsurf, the Neovim
plugin) apply to every project; setup writes them only with `--user`, and otherwise lists
them in the plan with what to run. With `--user` the plan marks each of them as outside the
repository. `tx0 init --agents` is `tx0 setup --yes` limited to the coding agents and
`AGENTS.md`, with the same rule.

The GitHub Actions workflow pins `actions/checkout` and the tx0 action by commit, checks
out the whole history without keeping the token in the checkout, and has a timeout, so it
passes tx0's own rules for workflows.

Every tool server entry runs `tx0 mcp` without a path, so the server works on the project
the client starts it in. Codex, Cline and Windsurf read only their global configuration,
so their entry applies to every project.

The GitHub workflow runs on pushes to the default branch and on pull requests. On pull
requests only findings that are new since the base fail it, and every finding is uploaded
to code scanning. The GitLab job is the one in
[`packaging/gitlab`](../packaging/gitlab/tx0.gitlab-ci.yml) with the version pinned: it does
the same with `--since` on merge requests, keeps the findings as `tx0.sarif`, and keeps the
binary and tx0's cache in GitLab's cache, per branch with a fallback to the default branch. Bitbucket Pipelines and Azure Pipelines are not set up yet: a
job that installs tx0 and runs `tx0 check --since <base>` does the same there.

Zed runs language servers through extensions, and there is no VS Code extension for tx0
yet, so both editors get the tool server only. In Helix an entry in `languages.toml`
replaces the servers of a language instead of adding to them, so setup lists Helix's
default servers before tx0. A language the file configures already is left alone, with a
note to add `"tx0"` to it by hand.

## How it changes files

- Files are extended, never replaced. JSON files get new entries, each inserted as a piece
  of text at the start of the object or array that receives it, so comments, trailing commas, key
  order and indentation stay as they were. TOML files get a new table, YAML files a new
  block, Markdown files a new section.
- An entry that exists is left as it is, whatever its value. A `tx0` server you configured
  yourself stays yours.
- A file that cannot be read, such as JSON with a syntax error, is left alone and the item
  is listed as left out, with the reason.
- Running setup again finds everything in place and writes nothing.

## Undo

`.tx0/setup.json` records every file setup wrote, with its content before and after. The
directory has its own `.gitignore`, since the record names files in the home directory.

`tx0 setup --undo` restores each file that is still as setup left it. If a file changed
since, only the text setup inserted is taken out; if that text changed too, the file is
left alone and named in the output. Files setup created are removed while unchanged, and
directories it created are removed when empty.

## Doctor

`tx0 doctor` checks, in this order:

- the version of the binary, and whether `PATH` finds the same one, since agents, hooks
  and editors start `tx0` by name;
- that `tx0.toml` is valid, and that the configuration files of each agent found can be
  read and have tx0's entries;
- that the Claude Code skill is in place, when Claude Code is installed;
- the tool server: it starts `tx0 mcp`, sends `initialize` and `tools/list` and expects an
  answer;
- the hook: it runs `tx0 hook` on a file with a known finding in a temporary directory and
  expects the finding and exit code 2;
- the cache directory, and whether a `tx0 daemon` serves the tree. The daemon is optional:
  without one, each run works alone through the shared cache.

Each problem comes with a fix. The exit code is 0 when everything works and 1 when a check
failed; warnings, such as an agent that is installed but not set up, do not fail it.

## Claude Code plugin

[`packaging/claude-plugin`](../packaging/claude-plugin) holds the same skill, tool server
and hook as a Claude Code plugin, with a marketplace file that lists it. To try it from a
checkout:

```
/plugin marketplace add ./packaging/claude-plugin
/plugin install tx0@tx0
```

The plugin expects `tx0` on `PATH`.
