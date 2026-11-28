//! The files `tx0 setup` writes, and the Claude Code plugin in `packaging/claude-plugin`,
//! which carries the same skill, server and hook.

/// The version of this binary, which the CI configuration pins.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The Claude Code skill, `.claude/skills/tx0/SKILL.md`.
pub(crate) const SKILL: &str = r#"---
name: tx0
description: Static analysis with tx0 for Go, Python, JavaScript, TypeScript, Java and C. Use after editing code in those languages, before finishing a task or committing, and when a hook or the user mentions tx0, a finding, or a finding id such as WQ9WMD91C. Covers checking, reading findings, fixing and suppressing them.
---

# tx0

tx0 is a static analyzer. It finds bugs and security problems, explains them and fixes
them where a fix keeps behaviour. Results are cached, so a check after an edit usually takes
milliseconds; run it as often as you like.

## When to run it

- After changing code, run `tx0 check --changed --format agent`. It reports only the
  findings that are new in the uncommitted changes.
- Before finishing a task, run it again. Leave no new finding without a fix or a reason.
- A hook may report "tx0 found new problems in the edited files" after an edit. Those
  findings come from that edit; deal with them before going on.
- Findings that existed before your change are not yours to fix unless you are asked to.

When the tx0 MCP server is connected, its tools do the same: `check` (with
`changed: true`), `check_text` for content not saved yet, `fix`, `explain` and `suppress`.

## Reading findings

```
tx0: 1 finding (1 warning) in 1 file; gate failed: findings 1 > 0
api/order.go
  WQ9WMD91C 14:2 warning tx0/go:self-assignment `total` is assigned to itself
    14 | 	total = total
       | 	^^^^^
    note: an assignment of a value to itself has no effect
next: tx0 explain ID | tx0 suppress ID --reason TEXT
```

- The first line counts the findings and gives the result of the gate.
- Findings are grouped by file. Each starts with its id, then line:column, the level
  (`error`, `warning` or `note`), the rule and the message. A fix, where one is known,
  follows as a diff.
- The id is the same on every machine and stays when unrelated code changes or the code
  is moved or reformatted. Commands take the full id or a unique prefix of 4 to 8 symbols;
  case does not matter.

## Fixing

- `tx0 fix --finding ID` applies the fix of one finding.
- `tx0 fix --dry-run --diff` shows every fix that keeps behaviour as a diff; `tx0 fix`
  applies them.
- `tx0 explain ID` shows the finding, why it matters and its fix. `tx0 explain RULE`
  describes a rule, such as `tx0 explain tx0/go:self-assignment`.
- Without a fix, change the code yourself and check again.

## Suppressing

If a finding is wrong, or the code is meant to be that way:

```
tx0 suppress ID --reason "why this is fine"
```

This writes the suppression comment in the syntax of the file and checks that it
suppresses only that finding. Do not write suppression comments by hand, and do not
suppress a finding only to make the check pass; tell the user instead.

## Commands

| Command | Does |
|---|---|
| `tx0 check --changed --format agent` | findings new in the uncommitted changes |
| `tx0 check --since main --format agent` | findings new since a revision |
| `tx0 check PATH --format agent` | all findings in some files or directories |
| `tx0 explain ID` or `tx0 explain RULE` | what a finding or rule means, and the fix |
| `tx0 fix --finding ID` | apply the fix of one finding |
| `tx0 suppress ID --reason TEXT` | suppress one finding, with a reason |
| `tx0 rules --path FILE` | the rules, and whether each runs on a file |

Exit codes: 0 passed, 1 findings fail the gate, 2 usage or configuration error, 3 tx0
could not run. The optional `tx0.toml` at the root sets the tier, excluded paths, rule
levels and the gate.
"#;

/// The marker line that starts the section in AGENTS.md or CLAUDE.md.
pub(crate) const SECTION_START: &str = "<!-- tx0 -->";

/// The section in AGENTS.md or CLAUDE.md, between markers so that it can be found again.
pub(crate) const SECTION: &str = "<!-- tx0 -->
## Static analysis

This repository is checked with [tx0](https://tx0.io). After changing code, run

    tx0 check --changed --format agent

It reports the findings that are new in your uncommitted changes, each with an id, the
line and a fix where one is known. Findings that existed before your change are not yours
to fix unless you are asked to.

- `tx0 fix --finding ID` applies the fix of one finding.
- `tx0 explain ID` says what a finding means and how to fix it.
- If a finding is wrong or intended, run `tx0 suppress ID --reason \"why\"`. Do not write
  suppression comments by hand.
<!-- /tx0 -->
";

/// The GitHub Actions workflow, `.github/workflows/tx0.yml`.
pub(crate) fn github_workflow(branch: &str) -> String {
    format!(
        "# Checks the code with tx0 (https://tx0.io). On pull requests only findings that are new
# since the base fail the check; every finding goes to code scanning.
name: tx0

on:
  push:
    branches: [{branch}]
  pull_request:

permissions:
  contents: read
  security-events: write

jobs:
  tx0:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: tx0io/tx0@v{VERSION}
        with:
          version: {VERSION}
"
    )
}

/// The marker that names the job in `.gitlab-ci.yml`.
pub(crate) const GITLAB_MARKER: &str = "tx0 check";

/// The GitLab CI job, appended to `.gitlab-ci.yml`.
pub(crate) fn gitlab_job() -> String {
    format!(
        "# Checks the code with tx0 (https://tx0.io). In merge requests only findings that are
# new since the base fail the job; every finding is kept as tx0.sarif.
tx0:
  image: alpine:3
  variables:
    TX0_VERSION: \"{VERSION}\"
    GIT_DEPTH: \"0\"
  rules:
    - if: $CI_PIPELINE_SOURCE == \"merge_request_event\"
    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH
  script:
    - apk add --no-cache curl git
    - curl -LsSf https://tx0.io/install.sh | sh
    - export PATH=\"$HOME/.local/bin:$PATH\"
    - tx0 check --format sarif > tx0.sarif || [ $? -eq 1 ]
    - if [ -n \"$CI_MERGE_REQUEST_DIFF_BASE_SHA\" ]; then tx0 check --since \"$CI_MERGE_REQUEST_DIFF_BASE_SHA\"; else tx0 check; fi
  artifacts:
    when: always
    paths:
      - tx0.sarif
"
    )
}

/// The command the pre-commit tools run.
pub(crate) const PRE_COMMIT_COMMAND: &str = "tx0 check --changed";

/// An entry of `repos` in `.pre-commit-config.yaml`, indented by `indent`.
pub(crate) fn pre_commit_repo(indent: &str) -> String {
    [
        "- repo: local",
        "  hooks:",
        "    - id: tx0",
        "      name: tx0",
        "      entry: tx0 check --changed",
        "      language: system",
        "      pass_filenames: false",
    ]
    .iter()
    .fold(String::new(), |mut out, line| {
        out.push_str(indent);
        out.push_str(line);
        out.push('\n');
        out
    })
}

/// Neovim 0.11 and later: `plugin/tx0.lua` in the configuration directory.
pub(crate) const NEOVIM: &str = r#"-- The tx0 language server: findings as you type, and fixes as code actions.
-- Written by `tx0 setup`; `tx0 setup --undo` removes it.
if vim.fn.has("nvim-0.11") == 1 then
  vim.lsp.config("tx0", {
    cmd = { "tx0", "lsp" },
    filetypes = { "c", "go", "java", "python", "javascript", "javascriptreact", "typescript", "typescriptreact" },
    root_markers = { "tx0.toml", ".git" },
  })
  vim.lsp.enable("tx0")
end
"#;

/// The languages of Helix that tx0 checks, with the servers Helix runs for them by
/// default, which an entry in languages.toml replaces rather than extends.
pub(crate) const HELIX_LANGUAGES: &[(&str, &str, &[&str])] = &[
    ("C", "c", &["clangd"]),
    ("Go", "go", &["gopls", "golangci-lint-lsp"]),
    ("Java", "java", &["jdtls"]),
    ("JavaScript", "javascript", &["typescript-language-server"]),
    ("JavaScript", "jsx", &["typescript-language-server"]),
    ("Python", "python", &["ty", "ruff", "jedi", "pylsp"]),
    ("TypeScript", "typescript", &["typescript-language-server"]),
    ("TypeScript", "tsx", &["typescript-language-server"]),
];

/// The plugin manifest of the Claude Code plugin.
#[cfg(test)]
pub(crate) const PLUGIN_MANIFEST: &str = r#"{
  "name": "tx0",
  "description": "Static analysis with tx0: findings after every edit, fixes and suppressions by id",
  "author": { "name": "Ole Meyer" },
  "homepage": "https://tx0.io",
  "repository": "https://github.com/tx0io/tx0",
  "license": "MIT OR Apache-2.0",
  "keywords": ["static-analysis", "linter", "security", "mcp"]
}
"#;

/// The marketplace that lists the plugin, for `/plugin marketplace add`.
#[cfg(test)]
pub(crate) const PLUGIN_MARKETPLACE: &str = r#"{
  "name": "tx0",
  "owner": { "name": "Ole Meyer" },
  "plugins": [
    {
      "name": "tx0",
      "source": "./tx0",
      "description": "Static analysis with tx0: findings after every edit, fixes and suppressions by id"
    }
  ]
}
"#;

/// The tool server of the plugin.
#[cfg(test)]
pub(crate) const PLUGIN_MCP: &str = r#"{
  "mcpServers": {
    "tx0": { "command": "tx0", "args": ["mcp"] }
  }
}
"#;

/// The hook of the plugin, the same as `tx0 setup` writes into `.claude/settings.json`.
#[cfg(test)]
pub(crate) const PLUGIN_HOOKS: &str = r#"{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|MultiEdit|Write",
        "hooks": [{ "type": "command", "command": "tx0 hook" }]
      }
    ]
  }
}
"#;

/// The files of the plugin package, relative to `packaging/claude-plugin`.
#[cfg(test)]
pub(crate) const PLUGIN_FILES: &[(&str, &str)] = &[
    (".claude-plugin/marketplace.json", PLUGIN_MARKETPLACE),
    ("tx0/.claude-plugin/plugin.json", PLUGIN_MANIFEST),
    ("tx0/.mcp.json", PLUGIN_MCP),
    ("tx0/hooks/hooks.json", PLUGIN_HOOKS),
    ("tx0/skills/tx0/SKILL.md", SKILL),
];
