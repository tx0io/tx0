//! `tx0 hook` and `tx0 init --agents`: tx0 in the edit loop of coding agents.
//!
//! A hook runs after an agent edited files. It checks those files and reports the findings
//! that are new against the last commit, in the agent format on standard error with exit
//! code 2, which hook runners such as Claude Code's feed back to the model. With nothing
//! new it prints nothing and exits with 0.

use std::fmt::Write as _;
use std::io::{BufRead, IsTerminal};
use std::path::{Path, PathBuf};

use tx0_diagnostics::{AgentReport, Finding, Look, Summary};
use tx0_json::Value;

use crate::check::{Tree, checker};
use crate::{Context, Error, State, Target, changes, last, timed};

/// Findings a hook shows at most; the summary counts the rest.
const HOOK_LIMIT: usize = 20;

pub(crate) const INIT: &str = r#"# Configuration of coding agents for tx0

## Claude Code

Tool server:

    claude mcp add tx0 -- tx0 mcp

Hook that checks every edited file and feeds new findings back (.claude/settings.json):

    {
      "hooks": {
        "PostToolUse": [
          {
            "matcher": "Edit|MultiEdit|Write",
            "hooks": [{ "type": "command", "command": "tx0 hook" }]
          }
        ]
      }
    }

## Clients that read `mcpServers` (for example Cursor, Gemini CLI, Claude Desktop)

    {
      "mcpServers": {
        "tx0": { "command": "tx0", "args": ["mcp"] }
      }
    }

## Codex (~/.codex/config.toml)

    [mcp_servers.tx0]
    command = "tx0"
    args = ["mcp"]

## Other hooks

Any client that runs a command after an edit can call `tx0 hook FILE...`, or pass the
hook's JSON on standard input with the edited path in `tool_input.file_path`. Exit code 2
means new findings are on standard error; 0 means nothing new; 1 means tx0 could not run.

## AGENTS.md

Add this section to the AGENTS.md (or CLAUDE.md) of the repository:

    ## Static analysis

    This repository is checked with tx0. After changing files, run

        tx0 check --changed --format agent

    It reports the findings that are new in your uncommitted changes, each with an id,
    the line, and a fix where one is known. Findings that existed before your change are
    not yours to fix unless you are asked to.

    - `tx0 fix --finding ID` applies the fix of one finding; `tx0 fix --dry-run --diff`
      shows every safe fix as a diff.
    - `tx0 explain ID` says what a finding means and how to fix it.
    - If a finding is wrong or intended, run `tx0 suppress ID --reason "why"`. Do not
      write suppression comments by hand.
    - Exit codes: 0 passed, 1 findings fail the gate, 2 usage or configuration error,
      3 tx0 could not run.
"#;

const HOOK_TITLE: &str = "tx0 found new problems in the edited files";

/// Checks the files an agent edited: those given, or those named in the hook's JSON on
/// standard input.
pub(crate) fn hook(
    files: &[&str],
    root: Option<&str>,
    context: &Context,
    mut input: impl BufRead,
) -> Result<(), Error> {
    let named: Vec<PathBuf> = if files.is_empty() {
        if std::io::stdin().is_terminal() {
            return Err(Error::Usage("hook needs files, or the hook's JSON on standard input".into()));
        }
        let mut text = String::new();
        input.read_to_string(&mut text).map_err(|e| Error::Io(PathBuf::from("<stdin>"), e))?;
        edited_paths(&text)?
    } else {
        files.iter().map(PathBuf::from).collect()
    };
    // Removed files have nothing to check.
    let existing: Vec<String> =
        named.iter().filter(|p| p.is_file()).filter_map(|p| p.to_str().map(str::to_owned)).collect();
    if existing.is_empty() {
        return Ok(());
    }
    let paths: Vec<&str> = existing.iter().map(String::as_str).collect();
    let target = Target::find(&paths, root)?;
    let rules = checker();
    let scope: Vec<String> = target
        .scope
        .iter()
        .filter(|path| rules.packs().iter().any(|pack| pack.handles(path)))
        .cloned()
        .collect();
    if scope.is_empty() {
        return Ok(());
    }
    let tree = Tree::open(&target.root, &rules, context, None)?;
    let checked = tree.check(&scope)?;
    let state = State::for_root(&tree.root, context);
    timed(context, "save last run", || last::save(&state.last, &checked, &tree.config_digest));
    let base = timed(context, "check at HEAD", || changes::at_head(&tree, &scope));
    let new: Vec<usize> = (0..checked.all.len()).filter(|&i| base.is_new(&checked.all[i])).collect();
    if new.is_empty() {
        return Ok(());
    }
    let mut shown = new.clone();
    shown.sort_by_key(|&i| (checked.all[i].severity, i));
    shown.truncate(HOOK_LIMIT);
    shown.sort_unstable();
    let findings: Vec<Finding> = shown.iter().map(|&i| checked.all[i].clone()).collect();
    let ids: Vec<String> = shown.iter().map(|&i| checked.ids[i].clone()).collect();
    let all_new: Vec<Finding> = new.iter().map(|&i| checked.all[i].clone()).collect();
    let mut summary = Summary::of(&all_new);
    if new.len() > shown.len() {
        summary.omitted = new.len() - shown.len();
        summary.limit = HOOK_LIMIT;
    }
    let console = &context.console;
    if console.progress() {
        // A person ran the hook in a terminal: the report as `tx0 check` draws it.
        let look = Look { color: console.stderr_color(), width: console.width(), links: None };
        let mut text = String::new();
        let _ = tx0_diagnostics::paint(&mut text, &look, tx0_diagnostics::Paint::Bold, HOOK_TITLE);
        text.push_str("\n\n");
        let refs: Vec<&Finding> = findings.iter().collect();
        let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let _ = tx0_diagnostics::write_terminal(&mut text, &refs, &id_refs, &checked.sources(), &look);
        let _ = crate::report::counts_line(&mut text, &look, &summary);
        text.push('\n');
        if summary.omitted > 0 {
            let _ = writeln!(text, "{} more not shown", crate::console::count(summary.omitted));
        }
        return Err(Error::Feedback(text));
    }
    let text = tx0_diagnostics::agent(&AgentReport {
        summary: &summary,
        findings: &findings,
        ids: &ids,
        status: None,
        gone: &[],
        sources: &checked.sources(),
    });
    Err(Error::Feedback(text.replacen("tx0: ", &format!("{HOOK_TITLE}: "), 1)))
}

/// The paths in a hook's JSON: `tool_input.file_path` and the like, relative to `cwd`.
fn edited_paths(text: &str) -> Result<Vec<PathBuf>, Error> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let value =
        tx0_json::parse(text).map_err(|e| Error::Invalid(format!("the hook's input is not JSON: {e}")))?;
    let cwd = value.get("cwd").and_then(Value::as_str).map(PathBuf::from);
    let mut found = Vec::new();
    let keys = ["file_path", "path", "notebook_path", "filePath"];
    let mut places: Vec<&Value> = vec![&value];
    if let Some(input) = value.get("tool_input") {
        places.insert(0, input);
        if let Some(edits) = input.get("edits").and_then(Value::as_array) {
            places.extend(edits);
        }
    }
    for place in places {
        for key in keys {
            if let Some(path) = place.get(key).and_then(Value::as_str) {
                let path = Path::new(path);
                let full = match &cwd {
                    Some(cwd) if path.is_relative() => cwd.join(path),
                    _ => path.to_owned(),
                };
                if !found.contains(&full) {
                    found.push(full);
                }
            }
        }
    }
    Ok(found)
}
