//! `tx0 setup` and `tx0 doctor` end to end, in temporary repositories with fake
//! configuration directories of every client in a temporary home directory.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{Project, Run, VSCODE_USER, have_git};

/// The name of the tx0 binary on this system.
const TX0: &str = if cfg!(windows) { "tx0.exe" } else { "tx0" };

/// Runs the binary with `PATH` limited to `bin`, which holds git and, when asked, tx0, so
/// that the programs installed on the machine do not count as clients.
fn tx0(project: &Project, args: &[&str]) -> Run {
    let mut path = vec![project.outside("bin")];
    // Git for Windows runs only from its own directory, which holds no clients.
    if cfg!(windows) {
        path.extend(git().and_then(|git| git.parent().map(Path::to_owned)));
    }
    project
        .command()
        .args(args)
        .env("PATH", std::env::join_paths(path).unwrap())
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap()
        .into()
}

/// Git on the `PATH` of the tests.
fn git() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
}

/// The directory of programs the runs see, with git in it.
fn bin(project: &Project, with_tx0: bool) {
    let bin = project.outside("bin");
    fs::create_dir_all(&bin).unwrap();
    if cfg!(unix)
        && let Some(git) = git()
    {
        link(&git, &bin.join("git"));
    }
    if with_tx0 {
        link(Path::new(env!("CARGO_BIN_EXE_tx0")), &bin.join(TX0));
    }
}

fn link(from: &Path, to: &Path) {
    let _ = fs::remove_file(to);
    #[cfg(unix)]
    std::os::unix::fs::symlink(from, to).unwrap();
    #[cfg(not(unix))]
    fs::copy(from, to).map(|_| ()).unwrap();
}

fn home(project: &Project, rel: &str) -> PathBuf {
    project.outside("home").join(rel)
}

fn write_home(project: &Project, rel: &str, text: &str) {
    let path = home(project, rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A repository on GitHub with Python and Go code.
fn repository(project: &Project, remote: &str) {
    project.write("app/main.py", "def f(x):\n    return x\n");
    project.write("cmd/main.go", "package main\n\nfunc main() {}\n");
    project.git(&["init", "-q", "-b", "main"]);
    project.git(&["remote", "add", "origin", remote]);
}

/// The configuration directories of every client and editor.
fn every_client(project: &Project) {
    for dir in [
        ".claude",
        ".codex",
        ".cursor",
        ".gemini",
        ".vscode",
        &format!("{VSCODE_USER}/globalStorage/saoudrizwan.claude-dev"),
        ".codeium/windsurf",
        ".config/zed",
        ".config/nvim",
        ".config/helix",
    ] {
        fs::create_dir_all(home(project, dir)).unwrap();
    }
    project.write(".aider.conf.yml", "model: sonnet\n");
}

/// Every file under the repository and the home directory, with its content.
fn snapshot(project: &Project) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for top in ["repo", "home"] {
        let base = project.outside(top);
        let mut stack = vec![base.clone()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                let rel = format!("{top}/{}", path.strip_prefix(&base).unwrap().display());
                if rel.starts_with("repo/.git/") || rel == "repo/.git" {
                    continue;
                }
                if path.is_dir() {
                    files.insert(format!("{rel}/"), String::new());
                    stack.push(path);
                } else {
                    files.insert(rel, fs::read_to_string(&path).unwrap_or_default());
                }
            }
        }
    }
    files
}

fn json(text: &str) -> tx0_json::Value {
    tx0_json::parse(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// The files of every client, CI, pre-commit tool and editor after setup.
fn every_file_is_written(project: &Project) {
    let mcp = json(&project.read(".mcp.json"));
    assert_eq!(
        mcp.get("mcpServers")
            .and_then(|s| s.get("tx0"))
            .and_then(|t| t.get("command"))
            .and_then(|c| c.as_str()),
        Some("tx0")
    );
    let settings = project.read(".claude/settings.json");
    assert!(json(&settings).get("hooks").and_then(|h| h.get("PostToolUse")).is_some(), "{settings}");
    assert!(settings.contains("\"tx0 hook\"") && settings.contains("\"tx0 hook --before\""), "{settings}");
    assert!(project.read(".claude/skills/tx0/SKILL.md").starts_with("---\nname: tx0\n"));
    assert!(project.read("AGENTS.md").contains("tx0 check --changed --hints --format agent"));
    let codex = fs::read_to_string(home(project, ".codex/config.toml")).unwrap();
    assert!(codex.contains("[mcp_servers.tx0]\ncommand = \"tx0\"\nargs = [\"mcp\"]\n"), "{codex}");
    for (file, key) in [
        (".cursor/mcp.json", "mcpServers"),
        (".gemini/settings.json", "mcpServers"),
        (".vscode/mcp.json", "servers"),
        (".zed/settings.json", "context_servers"),
    ] {
        assert!(json(&project.read(file)).get(key).and_then(|s| s.get("tx0")).is_some(), "{file}");
    }
    for file in [
        &format!("{VSCODE_USER}/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json"),
        ".codeium/windsurf/mcp_config.json",
    ] {
        let text = fs::read_to_string(home(project, file)).unwrap();
        assert!(json(&text).get("mcpServers").and_then(|s| s.get("tx0")).is_some(), "{file}");
    }
    assert_eq!(
        project.read(".aider.conf.yml"),
        "model: sonnet\nlint-cmd:\n  - \"tx0 hook\"\nauto-lint: true\nread:\n  - AGENTS.md\n"
    );
    let workflow = project.read(".github/workflows/tx0.yml");
    assert!(
        workflow.contains("uses: tx0io/tx0@efb2f97bd959de4a8131118215efa75c8a23c01d # v0.1.1")
            && workflow.contains("branches: [main]"),
        "{workflow}"
    );
    let pre_commit = project.read(".pre-commit-config.yaml");
    assert!(pre_commit.starts_with("repos:\n  - repo: local\n    hooks:\n      - id: tx0\n"), "{pre_commit}");
    assert!(
        pre_commit
            .ends_with("  - repo: https://example.com/hooks\n    rev: v1\n    hooks:\n      - id: fmt\n")
    );
    assert_eq!(project.read(".husky/pre-commit"), "tx0 check --changed\n");
    assert_eq!(
        project.read("lefthook.yml"),
        "pre-push:\n  commands:\n    test:\n      run: make test\n\npre-commit:\n  commands:\n    tx0:\n      run: tx0 check --changed\n"
    );
    assert!(
        fs::read_to_string(home(project, ".config/nvim/plugin/tx0.lua"))
            .unwrap()
            .contains("vim.lsp.enable(\"tx0\")")
    );
    let helix = project.read(".helix/languages.toml");
    assert!(
        helix.contains("[language-server.tx0]")
            && helix.contains("name = \"python\"")
            && helix.contains("name = \"go\""),
        "{helix}"
    );
    assert!(!helix.contains("name = \"java\""), "only languages of the tree: {helix}");
    assert_eq!(project.read(".tx0/.gitignore"), "*\n");
}

#[test]
fn every_client_is_set_up_and_undone() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    bin(&project, false);
    repository(&project, "git@github.com:example/shop.git");
    every_client(&project);
    project.write(
        ".pre-commit-config.yaml",
        "repos:\n  - repo: https://example.com/hooks\n    rev: v1\n    hooks:\n      - id: fmt\n",
    );
    fs::create_dir_all(project.root().join(".husky")).unwrap();
    project.write("lefthook.yml", "pre-push:\n  commands:\n    test:\n      run: make test\n");
    let before = snapshot(&project);

    let run = tx0(&project, &["setup", "--yes", "--user"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("found: Go, Python · GitHub"), "{}", run.stdout);
    assert!(
        run.stdout.contains("~/.codex/config.toml (new, outside the repository): tool server"),
        "the plan says which files are outside the repository: {}",
        run.stdout
    );
    for name in [
        "Claude Code",
        "Codex CLI",
        "Cursor",
        "Gemini CLI",
        "GitHub Copilot in VS Code",
        "Cline",
        "Windsurf",
        "Zed",
        "Aider",
        "GitHub Actions",
        "pre-commit",
        "husky",
        "lefthook",
        "Neovim",
        "Helix",
    ] {
        let set_up = run.stdout.lines().find(|l| l.starts_with("tx0 is set up for: ")).unwrap_or("");
        assert!(set_up.contains(name), "{name} in {}", run.stdout);
    }
    assert!(run.stdout.contains("try: tx0 check"), "{}", run.stdout);

    every_file_is_written(&project);

    // A second run finds everything in place and changes nothing.
    let after = snapshot(&project);
    let again = tx0(&project, &["setup", "--yes", "--user"]);
    assert_eq!(again.code, Some(0), "{again:?}");
    assert!(!again.stdout.contains("\nplan:"), "{}", again.stdout);
    assert!(again.stdout.contains("already set up: "), "{}", again.stdout);
    assert_eq!(snapshot(&project), after, "running setup twice changes nothing");

    let undo = tx0(&project, &["setup", "--undo"]);
    assert_eq!(undo.code, Some(0), "{undo:?}");
    assert!(undo.stdout.contains("removed .mcp.json"), "{}", undo.stdout);
    assert_eq!(snapshot(&project), before, "undo takes back exactly what setup wrote");
    let nothing = tx0(&project, &["setup", "--undo"]);
    assert!(nothing.stdout.contains("nothing to undo"), "{}", nothing.stdout);
}

#[test]
fn existing_files_are_extended_and_never_clobbered() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    bin(&project, false);
    repository(&project, "https://github.com/example/shop");
    for dir in [".claude", ".cursor", ".vscode", ".codex"] {
        fs::create_dir_all(home(&project, dir)).unwrap();
    }
    let settings = "{\n    \"permissions\": { \"allow\": [\"Bash(make:*)\"] },\n    \"hooks\": {\n        \"PostToolUse\": [\n            { \"matcher\": \"Write\", \"hooks\": [{ \"type\": \"command\", \"command\": \"fmt\" }] }\n        ]\n    }\n}\n";
    project.write(".claude/settings.json", settings);
    let vscode = "// shared servers\n{\n  \"servers\": {\n    \"db\": { \"type\": \"stdio\", \"command\": \"db-mcp\" }, // keep me\n  },\n}\n";
    project.write(".vscode/mcp.json", vscode);
    let cursor =
        "{ \"mcpServers\": { \"tx0\": { \"command\": \"/opt/tx0\", \"args\": [\"mcp\", \"--tier\"] } } }\n";
    project.write(".cursor/mcp.json", cursor);
    let codex = "# my settings\nmodel = \"o4\"\n\n[mcp_servers.other]\ncommand = \"x\"\n";
    write_home(&project, ".codex/config.toml", codex);
    let agents = "# Agents\n\nRun `make test` before committing.";
    project.write("AGENTS.md", agents);
    project.write("vendor/lib/x.go", "package lib\n");
    project.write(".github/workflows/ci.yml", "on: push\n");
    project.write("CLAUDE.md", "Read AGENTS.md first.\n");

    let run = tx0(&project, &["setup", "--yes", "--user"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    let new_settings = project.read(".claude/settings.json");
    assert!(new_settings.contains("\"permissions\": { \"allow\": [\"Bash(make:*)\"] },"), "{new_settings}");
    assert!(new_settings.contains(
        "{ \"matcher\": \"Write\", \"hooks\": [{ \"type\": \"command\", \"command\": \"fmt\" }] }"
    ));
    assert!(
        new_settings
            .contains("            {\n                \"matcher\": \"Edit|MultiEdit|Write|NotebookEdit\","),
        "the file's indentation: {new_settings}"
    );
    let new_vscode = project.read(".vscode/mcp.json");
    assert!(new_vscode.starts_with("// shared servers\n{\n  \"servers\": {\n    \"tx0\": {"), "{new_vscode}");
    assert!(
        new_vscode
            .contains("\"db\": { \"type\": \"stdio\", \"command\": \"db-mcp\" }, // keep me\n  },\n}\n")
    );
    assert_eq!(project.read(".cursor/mcp.json"), cursor, "an existing tx0 entry is the user's");
    let new_codex = fs::read_to_string(home(&project, ".codex/config.toml")).unwrap();
    assert_eq!(new_codex, format!("{codex}\n[mcp_servers.tx0]\ncommand = \"tx0\"\nargs = [\"mcp\"]\n"));
    let new_agents = project.read("AGENTS.md");
    assert!(new_agents.starts_with(&format!("{agents}\n\n<!-- tx0:begin -->\n")), "{new_agents}");
    assert_eq!(project.read("CLAUDE.md"), "Read AGENTS.md first.\n", "CLAUDE.md points to AGENTS.md");
    assert_eq!(project.read("tx0.toml").lines().last(), Some("exclude = [\"vendor/**\"]"));
    assert!(project.root().join(".github/workflows/tx0.yml").is_file());

    // Someone edits a file after setup; undo takes out only setup's part of it.
    let edited = format!("{new_agents}\nMore notes.\n");
    project.write("AGENTS.md", &edited);
    let undo = tx0(&project, &["setup", "--undo"]);
    assert_eq!(undo.code, Some(0), "{undo:?}");
    assert!(undo.stdout.contains("took the tx0 entry out of AGENTS.md"), "{}", undo.stdout);
    assert_eq!(project.read("AGENTS.md"), format!("{agents}\nMore notes.\n"));
    assert_eq!(project.read(".claude/settings.json"), settings);
    assert_eq!(project.read(".vscode/mcp.json"), vscode);
    assert_eq!(fs::read_to_string(home(&project, ".codex/config.toml")).unwrap(), codex);
    assert!(!project.root().join("tx0.toml").exists());
    assert!(!project.root().join(".github/workflows/tx0.yml").exists());
    assert!(project.root().join(".github/workflows/ci.yml").exists());
}

#[test]
fn files_outside_the_repository_are_written_only_with_user() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    bin(&project, false);
    repository(&project, "git@github.com:example/shop.git");
    every_client(&project);
    let home_before: BTreeMap<String, String> =
        snapshot(&project).into_iter().filter(|(path, _)| path.starts_with("home/")).collect();
    let run = tx0(&project, &["setup", "--yes"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    for line in [
        "left out: Codex CLI [codex]\n  ~/.codex/config.toml is outside the repository and applies to every project; run `tx0 setup --user` to add the tool server `tx0 mcp` there\n",
        "~/.config/nvim/plugin/tx0.lua is outside the repository and applies to every project; run `tx0 setup --user` to add the language server `tx0 lsp` there\n",
    ] {
        assert!(run.stdout.contains(line), "{line}\n{}", run.stdout);
    }
    let home_after: BTreeMap<String, String> =
        snapshot(&project).into_iter().filter(|(path, _)| path.starts_with("home/")).collect();
    assert_eq!(home_after, home_before, "nothing outside the repository is written");
    assert!(project.root().join(".mcp.json").is_file());

    // The workflow passes tx0's own rules for workflows.
    let workflow = project.read(".github/workflows/tx0.yml");
    assert!(
        workflow.contains("persist-credentials: false") && workflow.contains("timeout-minutes:"),
        "{workflow}"
    );
    let check = project.tx0(&["check", "--tier", "all", "--format", "json", ".github/workflows/tx0.yml"]);
    assert!(!check.stdout.contains("\"rule\":\"actions:"), "{}", check.stdout);
}

#[test]
fn a_file_that_cannot_be_read_is_left_alone() {
    let project = Project::new();
    bin(&project, false);
    fs::create_dir_all(home(&project, ".gemini")).unwrap();
    project.write(".git/HEAD", "ref: refs/heads/main\n");
    project.write(".gemini/settings.json", "{ \"mcpServers\": [ }");
    let run = tx0(&project, &["setup", "--yes"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("left out: Gemini CLI [gemini]"), "{}", run.stdout);
    assert!(run.stdout.contains("is not valid JSON"), "{}", run.stdout);
    assert_eq!(project.read(".gemini/settings.json"), "{ \"mcpServers\": [ }");
}

#[test]
fn a_dry_run_prints_diffs_and_writes_nothing() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    bin(&project, false);
    repository(&project, "git@github.com:example/shop.git");
    fs::create_dir_all(home(&project, ".claude")).unwrap();
    let before = snapshot(&project);
    let run = tx0(&project, &["setup", "--dry-run"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("--- a/.mcp.json\n+++ b/.mcp.json\n"), "{}", run.stdout);
    assert!(run.stdout.contains("+++ b/.github/workflows/tx0.yml"), "{}", run.stdout);
    assert!(run.stdout.contains("+  \"mcpServers\": {"), "{}", run.stdout);
    assert!(run.stdout.ends_with("Nothing was written (--dry-run).\n"), "{}", run.stdout);
    assert_eq!(snapshot(&project), before);

    // Without a terminal and without --yes, the plan is only shown.
    let shown = tx0(&project, &["setup"]);
    assert_eq!(shown.code, Some(0), "{shown:?}");
    assert!(
        shown.stdout.contains(
            "plan:\n  [x] Claude Code [claude]\n        .mcp.json (new): tool server `tx0 mcp`\n        .claude/settings.json (new): hooks"
        ),
        "{}",
        shown.stdout
    );
    assert!(shown.stdout.contains("Run `tx0 setup --yes`"), "{}", shown.stdout);
    assert_eq!(snapshot(&project), before);

    let skipped = tx0(&project, &["setup", "--yes", "--skip", "github-actions", "--skip", "agents-md"]);
    assert_eq!(skipped.code, Some(0), "{skipped:?}");
    assert!(!project.root().join(".github").exists());
    assert!(!project.root().join("AGENTS.md").exists());
    assert!(project.root().join(".mcp.json").exists());
    assert!(project.root().join(".claude/skills/tx0/SKILL.md").exists());
    let unknown = tx0(&project, &["setup", "--skip", "emacs"]);
    assert_eq!(unknown.code, Some(2), "{unknown:?}");
    assert!(unknown.stderr.contains("no item `emacs`"), "{}", unknown.stderr);
}

#[test]
fn gitlab_gets_a_job_appended() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    bin(&project, false);
    repository(&project, "git@gitlab.com:example/shop.git");
    let ci = "stages: [test]\n\nunit:\n  script: make test\n";
    project.write(".gitlab-ci.yml", ci);
    let run = tx0(&project, &["setup", "--yes"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    let text = project.read(".gitlab-ci.yml");
    assert!(text.starts_with(&format!("{ci}\n# Checks the code with tx0")), "{text}");
    assert!(text.contains("CI_MERGE_REQUEST_DIFF_BASE_SHA"), "{text}");
    assert!(text.contains("fallback_keys:\n      - tx0-$TX0_VERSION-$CI_DEFAULT_BRANCH"), "{text}");
    assert!(text.contains("echo /.tx0-cache/ >> .git/info/exclude"), "{text}");
    assert!(text.contains("tx0 cache prune --budget"), "{text}");
    assert!(run.stdout.contains("tx0 is set up for: GitLab CI."), "{}", run.stdout);
    assert!(
        run.stdout.contains("found: Go, Python · GitLab · GitLab CI · no coding agents"),
        "{}",
        run.stdout
    );
    let again = tx0(&project, &["setup", "--yes"]);
    assert_eq!(project.read(".gitlab-ci.yml"), text, "{again:?}");
}

#[test]
fn doctor_checks_the_setup_and_names_fixes() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    bin(&project, true);
    repository(&project, "git@github.com:example/shop.git");
    fs::create_dir_all(home(&project, ".claude")).unwrap();
    let before = tx0(&project, &["doctor"]);
    assert_eq!(before.code, Some(0), "{before:?}");
    assert!(
        before
            .stdout
            .contains("warn  Claude Code is installed but not set up for tx0\n      fix: run `tx0 setup`"),
        "{}",
        before.stdout
    );
    assert!(
        before.stdout.ends_with("\ntx0 works; see the 2 warnings above\n")
            && !before.stdout.contains("everything works"),
        "warnings and a verdict that agree: {}",
        before.stdout
    );
    assert_eq!(tx0(&project, &["setup", "--yes"]).code, Some(0));
    let run = tx0(&project, &["doctor"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    for line in [
        "ok    PATH finds the same version at ",
        "ok    Claude Code is configured",
        "ok    the Claude Code skill is in place",
        "ok    the tool server answers, with ",
        "ok    the hook reports a finding in an edited file",
        "ok    cache at ",
        "ok    no daemon runs",
        "everything works",
    ] {
        assert!(run.stdout.contains(line), "{line}\n{}", run.stdout);
    }

    // A configuration that runs tx0 in an older way is not called "not set up".
    let settings = project.read(".claude/settings.json");
    project.write(
        ".claude/settings.json",
        "{\"hooks\":{\"PostToolUse\":[{\"matcher\":\"Edit\",\"hooks\":[{\"type\":\"command\",\"command\":\"tx0 hook\"}]}]}}\n",
    );
    let older = tx0(&project, &["doctor"]);
    assert!(
        older.stdout.contains(
            "warn  Claude Code runs tx0, but its configuration differs from what `tx0 setup` writes now"
        ),
        "{}",
        older.stdout
    );
    assert!(!older.stdout.contains("not set up"), "{}", older.stdout);
    project.write(".claude/settings.json", &settings);

    // A broken configuration file and a missing binary are failures with fixes.
    project.write(".claude/settings.json", "{ \"hooks\": ");
    fs::remove_file(project.outside("bin").join(TX0)).unwrap();
    let broken = tx0(&project, &["doctor"]);
    assert_eq!(broken.code, Some(1), "{broken:?}");
    assert!(broken.stdout.contains("fail  tx0 is not on PATH"), "{}", broken.stdout);
    assert!(
        broken.stdout.contains("fail  .claude/settings.json cannot be read")
            || broken.stdout.contains("settings.json cannot be read"),
        "{}",
        broken.stdout
    );
    assert!(broken.stdout.contains("problems found"), "{}", broken.stdout);
}

#[test]
fn help_names_setup_and_doctor() {
    let project = Project::new();
    let run = project.tx0(&[]);
    assert!(run.stdout.contains("  setup ") && run.stdout.contains("  doctor "), "{}", run.stdout);
    let help = project.tx0(&["setup", "--help"]);
    assert!(help.stdout.starts_with("usage: tx0 setup"), "{}", help.stdout);
    let help = project.tx0(&["doctor", "--help"]);
    assert!(help.stdout.starts_with("usage: tx0 doctor"), "{}", help.stdout);
}

/// Puts a program named tx0 into the directory of programs: a script that prints `output`
/// for `--version`, or a file that cannot run at all.
fn fake_tx0(project: &Project, runs: bool) {
    let bin = project.outside("bin");
    fs::create_dir_all(&bin).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = bin.join("tx0");
        let text = if runs { "#!/bin/sh\necho tx0 0.0.1\n" } else { "#!/nonexistent/interpreter\n" };
        fs::write(&path, text).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(windows)]
    {
        if runs {
            fs::write(bin.join("tx0.cmd"), "@echo tx0 0.0.1\r\n").unwrap();
        } else {
            fs::write(bin.join("tx0.exe"), b"not a program").unwrap();
        }
    }
}

#[test]
fn doctor_names_another_version_a_broken_binary_and_a_broken_configuration() {
    let project = Project::new();
    bin(&project, false);
    project.write("main.go", "package main\n\nfunc main() {}\n");
    project.write("tx0.toml", "tier = \"default\"\n");

    fake_tx0(&project, true);
    let other = tx0(&project, &["doctor"]);
    assert!(
        other.stdout.contains("warn  PATH finds tx0 0.0.1 at ")
            && other.stdout.contains("fix: update or remove the other binary"),
        "{}",
        other.stdout
    );
    assert!(other.stdout.contains("ok    tx0.toml is valid"), "{}", other.stdout);

    let _ = fs::remove_file(project.outside("bin/tx0"));
    let _ = fs::remove_file(project.outside("bin/tx0.cmd"));
    fake_tx0(&project, false);
    project.write("tx0.toml", "teir = \"strict\"\n");
    let broken = tx0(&project, &["doctor"]);
    assert_eq!(broken.code, Some(1), "{broken:?}");
    assert!(broken.stdout.contains(" does not run\n      fix: reinstall tx0"), "{}", broken.stdout);
    assert!(broken.stdout.contains("fail  tx0.toml: "), "{}", broken.stdout);
    assert!(broken.stdout.contains("fail  the tool server does not answer: "), "{}", broken.stdout);
    assert!(broken.stdout.contains("fail  the hook does not work: "), "{}", broken.stdout);

    let usage = tx0(&project, &["doctor", "extra"]);
    assert_eq!(usage.code, Some(2), "{usage:?}");
    assert!(usage.stderr.contains("unknown argument for doctor: extra"), "{}", usage.stderr);
}

/// A cache that cannot be written is a warning: tx0 falls back to the temporary directory.
#[cfg(unix)]
#[test]
fn doctor_warns_of_a_cache_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    bin(&project, true);
    project.write("main.go", "package main\n\nfunc main() {}\n");
    let cache = project.cache();
    fs::create_dir_all(&cache).unwrap();
    fs::set_permissions(&cache, fs::Permissions::from_mode(0o555)).unwrap();
    let writable = fs::write(cache.join("probe"), b"x").is_ok();
    let run = tx0(&project, &["doctor"]);
    fs::set_permissions(&cache, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        return;
    }
    assert!(run.stdout.contains("is not writable"), "{}", run.stdout);
    assert!(run.stdout.contains("fix: set TX0_CACHE to a writable directory"), "{}", run.stdout);
}
