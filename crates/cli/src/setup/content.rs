//! The files `tx0 setup` writes, and the Claude Code plugin in `packaging/claude-plugin`,
//! which carries the same skill, server and hook.

/// The version of this binary, which the CI configuration pins.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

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
    timeout-minutes: 30
    steps:
      # The whole history, so that the base of a pull request is there without a fetch.
      - uses: actions/checkout@{CHECKOUT_COMMIT} # {CHECKOUT_TAG}
        with:
          fetch-depth: 0
          persist-credentials: false
      - uses: tx0io/tx0@{ACTION_COMMIT} # {ACTION_TAG}
        with:
          version: {VERSION}
"
    )
}

/// The commit of the action that the workflow pins, with its tag: the newest release
/// before this one, since a release cannot name its own commit. The action installs the
/// version named in `version`. Updated after each release.
const ACTION_COMMIT: &str = "efb2f97bd959de4a8131118215efa75c8a23c01d";
const ACTION_TAG: &str = "v0.1.1";

/// The commit of `actions/checkout` that the workflow pins, with its tag.
const CHECKOUT_COMMIT: &str = "08c6903cd8c0fde910a37f88322edcfb5dd907a8";
const CHECKOUT_TAG: &str = "v5.0.0";

/// The marker that names the job in `.gitlab-ci.yml`.
pub(crate) const GITLAB_MARKER: &str = "tx0 check";

/// The GitLab CI job, appended to `.gitlab-ci.yml`: the job of
/// `packaging/gitlab/tx0.gitlab-ci.yml` with the version pinned.
pub(crate) fn gitlab_job() -> String {
    format!(
        "# Checks the code with tx0 (https://tx0.io). In merge requests only findings that are
# new since the base fail the job; every finding is kept as tx0.sarif. The binary and
# tx0's cache are kept per branch, and a branch without one starts from the default
# branch's.
tx0:
  image: alpine:3
  variables:
    TX0_VERSION: \"{VERSION}\"
    # The size the cache is pruned to before GitLab saves it.
    TX0_CACHE_BUDGET: 2G
{GITLAB_JOB}"
    )
}

/// The job of `packaging/gitlab/tx0.gitlab-ci.yml` from its own variables on.
const GITLAB_JOB: &str = r#"    GIT_DEPTH: "0"
    # GitLab only caches paths inside the project directory.
    TX0_CACHE: $CI_PROJECT_DIR/.tx0-cache
    TX0_INSTALL_DIR: $CI_PROJECT_DIR/.tx0-cache/bin
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH
  cache:
    key: tx0-$TX0_VERSION-$CI_COMMIT_REF_SLUG
    fallback_keys:
      - tx0-$TX0_VERSION-$CI_DEFAULT_BRANCH
    paths:
      - .tx0-cache/bin
      - .tx0-cache/store
    when: always
  script:
    - apk add --no-cache curl git
    # The cache lies in the work tree; git, and so tx0, must not see it as part of the code.
    - mkdir -p .git/info && echo /.tx0-cache/ >> .git/info/exclude
    - |
      # A cached binary is only kept for a pinned version; `latest` is installed each time
      if [ -z "$TX0_VERSION" ] || [ ! -x "$TX0_INSTALL_DIR/tx0" ]; then
        curl --proto '=https' -LsSf https://tx0.io/install.sh | sh
      fi
      export PATH="$TX0_INSTALL_DIR:$PATH"
      # Code scanning wants every finding; the gate is the second check's
      sarif=0
      tx0 check --format sarif > tx0.sarif || sarif=$?
      code=0
      if [ -n "$CI_MERGE_REQUEST_DIFF_BASE_SHA" ]; then
        tx0 check --since "$CI_MERGE_REQUEST_DIFF_BASE_SHA" || code=$?
      else
        tx0 check || code=$?
      fi
      [ "$code" = 0 ] && [ "$sarif" -ge 2 ] && code=$sarif
      tx0 cache prune --budget "$TX0_CACHE_BUDGET" > /dev/null || true
      exit $code
  artifacts:
    when: always
    paths:
      - tx0.sarif
"#;

/// The command the pre-commit tools run.
pub(crate) const PRE_COMMIT_COMMAND: &str = "tx0 check --changed";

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

/// The files of the plugin package, relative to `packaging/claude-plugin`: the tool server,
/// hooks and skill are what `tx0 setup` writes for Claude Code.
#[cfg(test)]
pub(crate) fn plugin_files() -> Vec<(&'static str, String)> {
    let claude = crate::clients::claude();
    let of = |path: &str| {
        let change = claude.iter().find(|c| c.path == path).expect("a change of Claude Code");
        change.apply(None).expect("a new file").expect("content")
    };
    vec![
        (".claude-plugin/marketplace.json", PLUGIN_MARKETPLACE.to_owned()),
        ("tx0/.claude-plugin/plugin.json", PLUGIN_MANIFEST.to_owned()),
        ("tx0/.mcp.json", of(".mcp.json")),
        ("tx0/hooks/hooks.json", of(".claude/settings.json")),
        ("tx0/skills/tx0/SKILL.md", of(crate::clients::SKILL_PATH)),
    ]
}

#[cfg(test)]
mod tests {
    /// The job setup appends is the job of the GitLab template, with the version pinned.
    #[test]
    fn the_gitlab_job_is_the_template_s() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/gitlab/tx0.gitlab-ci.yml");
        let template = std::fs::read_to_string(path).unwrap();
        assert!(
            template.ends_with(super::GITLAB_JOB),
            "packaging/gitlab/tx0.gitlab-ci.yml and GITLAB_JOB differ"
        );
        assert!(super::gitlab_job().ends_with(super::GITLAB_JOB));
        assert!(template.contains("  TX0_CACHE_BUDGET: 2G\n"));
    }
}
