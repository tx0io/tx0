//! The agent loop end to end: hooks that report only what an agent introduced in its
//! session, certainty and budgets, the tools `check_changed`, `explain`, `fix`, `suppress`,
//! `rules_for` and `status`, and `tx0 init --agents` for every client.

mod common;

use std::fmt::Write as _;

use common::{Project, Run, VSCODE_USER, array_at, at, have_git, json, str_at, u64_at};
use tx0_json::Value;

const GO_OLD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";

fn committed(project: &Project) {
    project.git(&["init", "-q"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);
}

/// The JSON Claude Code sends to a hook for an edit of `path` in session `session`.
fn payload(project: &Project, session: &str, event: &str, path: &str) -> String {
    format!(
        r#"{{"session_id":"{session}","cwd":{},"hook_event_name":"{event}","tool_name":"Edit","tool_input":{{"file_path":{}}}}}"#,
        Value::String(project.root().display().to_string()).to_json(),
        Value::String(path.to_owned()).to_json()
    )
}

fn after(project: &Project, session: &str, path: &str, extra: &[&str]) -> Run {
    let mut args = vec!["hook"];
    args.extend(extra);
    project.tx0_with_input(&args, payload(project, session, "PostToolUse", path).as_bytes())
}

fn before(project: &Project, session: &str, path: &str) -> Run {
    let run = project
        .tx0_with_input(&["hook", "--before"], payload(project, session, "PreToolUse", path).as_bytes());
    assert_eq!(run.code, Some(0), "a hook before an edit never blocks: {run:?}");
    assert!(run.stdout.is_empty() && run.stderr.is_empty(), "{run:?}");
    run
}

#[test]
fn hooks_report_only_what_the_session_introduced() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    committed(&project);
    // A change made before the agent's session, with a finding of its own.
    let dirty = GO_OLD.replace("\t_ = x\n", "\t_ = x\n\tu := 1\n\tu = u\n\t_ = u\n");
    project.write("main.go", &dirty);

    // Without a hook before the edit the base is the commit: the user's change counts.
    let edited = dirty.replace("func main() {\n", "func main() {\n\tv := 2\n\tv = v\n\t_ = v\n");
    project.write("main.go", &edited);
    let head_based = after(&project, "s1", "main.go", &[]);
    assert_eq!(head_based.code, Some(2), "{head_based:?}");
    assert!(
        head_based.stderr.starts_with("tx0: 2 new problems (2 warnings) in 1 file"),
        "{}",
        head_based.stderr
    );

    // With it, the base is the file as it was: only the agent's finding is reported.
    project.write("main.go", &dirty);
    before(&project, "s2", "main.go");
    project.write("main.go", &edited);
    let run = after(&project, "s2", "main.go", &[]);
    assert_eq!(run.code, Some(2), "{run:?}");
    let text = &run.stderr;
    assert!(
        text.starts_with(
            "tx0: 1 new problem (1 warning) in 1 file; 2 found before your changes, not shown\nmain.go\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("`v` is assigned to itself") && !text.contains("`u`") && !text.contains("`x`"),
        "{text}"
    );
    assert!(text.contains("    why: "), "every finding has one line of why: {text}");
    assert!(text.contains("    fix (safe): remove the assignment\n"), "{text}");
    assert!(
        text.ends_with("next: tx0 fix --finding ID | tx0 explain ID | tx0 suppress ID --reason TEXT\n"),
        "{text}"
    );
    // Once per session: the finding of the change from before the session is named.
    assert!(
        text.contains(
            "note: 1 finding in changes not committed before this session counts as there before and not reported; `tx0 check --changed --hints --format agent` shows them\n"
        ),
        "{text}"
    );

    // A later edit keeps the first base; moving old code around reports nothing new.
    let moved = edited
        .replace("\tu := 1\n\tu = u\n\t_ = u\n", "")
        .replace("func main() {\n", "func main() {\n\tu := 1\n\tu = u\n\t_ = u\n");
    before(&project, "s2", "main.go");
    project.write("main.go", &moved);
    let again = after(&project, "s2", "main.go", &[]);
    assert_eq!(again.code, Some(2), "{again:?}");
    assert!(again.stderr.starts_with("tx0: 1 new problem"), "{}", again.stderr);
    assert!(!again.stderr.contains("note: "), "the note comes once: {}", again.stderr);
    assert!(!again.stderr.contains("fixed"), "{}", again.stderr);

    // Back to the content before the session: nothing can be new, and nothing is checked.
    project.write("main.go", &dirty);
    let back = after(&project, "s2", "main.go", &["--timings"]);
    assert_eq!(back.code, Some(0), "{back:?}");
    assert!(!back.stderr.contains("check:"), "{}", back.stderr);
    // What was reported is gone, and the agent is told.
    let id = again.stderr.lines().nth(2).and_then(|l| l.split_whitespace().next()).unwrap().to_owned();
    let context = json(back.stdout.trim());
    assert_eq!(
        str_at(&context, "hookSpecificOutput.additionalContext"),
        format!("tx0: no new problems\nfixed 1: {id}\n")
    );

    // A file the agent creates has an empty base.
    before(&project, "s2", "new.go");
    project.write("new.go", GO_OLD);
    let created = after(&project, "s2", "new.go", &[]);
    assert_eq!(created.code, Some(2), "{created:?}");
}

#[test]
fn less_certain_findings_are_hints_that_do_not_block() {
    let project = Project::new();
    project.write("tx0.toml", format!("{}\n", common::ALL_TIER));
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    // Outside a repository and without a base, everything in the file is new.
    let hint = after(&project, "h", "p.go", &[]);
    assert_eq!(hint.code, Some(0), "a rule of the tier `all` does not block: {hint:?}");
    let output = json(hint.stdout.trim());
    assert_eq!(str_at(&output, "hookSpecificOutput.hookEventName"), "PostToolUse");
    let context = str_at(&output, "hookSpecificOutput.additionalContext");
    assert!(
        context.starts_with("tx0: no new problems; 1 hint\nhints (less certain rules, not blocking, also at level error):\np.go\n"),
        "{context}"
    );
    assert!(context.contains("tx0/go:redundant-break"), "{context}");
    assert!(
        context.contains("    fix (safe): ") && context.contains("    -\t\tbreak\n"),
        "the fix as a diff: {context}"
    );

    let plain = project.tx0(&["hook", "p.go"]);
    assert_eq!(plain.code, Some(0), "{plain:?}");
    assert!(
        plain.stdout.starts_with("tx0: no new problems; 1 hint\n"),
        "without an event, text: {}",
        plain.stdout
    );

    let blocking = after(&project, "h", "p.go", &["--block", "low"]);
    assert_eq!(blocking.code, Some(2), "{blocking:?}");
    assert!(blocking.stderr.starts_with("tx0: 1 new problem"), "{}", blocking.stderr);
    let bad = project.tx0(&["hook", "--block", "sure", "p.go"]);
    assert_eq!(bad.code, Some(1), "{bad:?}");

    let explained = project.tx0(&["explain", "tx0/go:self-assignment"]);
    assert!(explained.stdout.contains("certainty: high (tier default"), "{}", explained.stdout);
}

/// The rules of the findings of `check_changed`, sorted, with whether each blocks.
fn changed_rules(reply: &Value) -> Vec<(String, bool)> {
    let mut found: Vec<(String, bool)> = array_at(reply, "result.structuredContent.findings")
        .iter()
        .map(|f| (str_at(f, "rule").to_owned(), at(f, "blocking").as_bool().unwrap()))
        .collect();
    found.sort();
    found
}

/// The rules of the findings a hook reported, with whether each blocks: those on standard
/// error with exit code 2 block, hints in `additionalContext` do not.
fn hook_rules(run: &Run) -> Vec<(String, bool)> {
    let context = if run.stdout.trim().is_empty() {
        String::new()
    } else {
        str_at(&json(run.stdout.trim()), "hookSpecificOutput.additionalContext").to_owned()
    };
    let mut found = Vec::new();
    for (text, blocking) in [(run.stderr.as_str(), run.code == Some(2)), (context.as_str(), false)] {
        let mut hints = false;
        for line in text.lines() {
            hints |= line.starts_with("hints");
            let rule = line.split_whitespace().nth(3).filter(|w| w.starts_with("tx0/"));
            if let (true, Some(rule)) = (line.starts_with("  ") && !line.starts_with("   "), rule) {
                found.push((rule.to_owned(), blocking && !hints));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn the_hook_and_the_tools_report_the_same_findings() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    let old = "export function f(x: number): number {\n  return x;\n}\n";
    project.write("src/a.ts", old);
    project.write("src/a.test.ts", "import { f } from './a';\n\nit('f', () => {\n  f(1);\n});\n");
    committed(&project);
    let mut server = Server::start(&project);
    server
        .send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    let (nothing, _) = text_of(&server.send(&call(1, "check_changed", "{}")));
    assert!(nothing.starts_with("tx0: no files changed since the session started\n"), "{nothing}");
    // A logic error in a condition, and a test that keeps the others from running: neither is
    // left to the end.
    before(&project, "same", "src/a.ts");
    project.write(
        "src/a.ts",
        "export function f(x: number): number {\n  if (x === NaN) return 0;\n  return x;\n}\n",
    );
    let hook = after(&project, "same", "src/a.ts", &[]);
    before(&project, "same", "src/a.test.ts");
    project.write("src/a.test.ts", "import { f } from './a';\n\nit.only('f', () => {\n  f(1);\n});\n");
    let test_hook = after(&project, "same", "src/a.test.ts", &[]);
    let mut hooked = hook_rules(&hook);
    hooked.extend(hook_rules(&test_hook));
    hooked.sort();
    assert!(hooked.iter().any(|(r, _)| r == "tx0/ts:nan-equality-test"), "{hook:?}");
    assert!(hooked.iter().any(|(r, _)| r == "tx0/ts:focused-test"), "{test_hook:?}");
    let reply = server.send(&call(2, "check_changed", "{}"));
    assert_eq!(changed_rules(&reply), hooked, "{reply:?}");
    server.finish();
    let cli = project.tx0(&["check", "--changed", "--format", "json"]);
    let mut checked: Vec<String> = cli.stdout.lines().map(|l| str_at(&json(l), "rule").to_owned()).collect();
    checked.sort();
    assert_eq!(checked, hooked.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>(), "{cli:?}");

    // `profile = "none"` is accepted, and [hook] gives the hook a profile of its own, which
    // `explain` names.
    project.write("tx0.toml", "tier = \"recommended\"\nprofile = \"none\"\n[hook]\nprofile = \"agent\"\n");
    let checked = project.tx0(&["check", "src/a.ts"]);
    assert_eq!(checked.code, Some(1), "{checked:?}");
    let explained = project.tx0(&["explain", "tx0/go:sql-query-from-request", "main.go"]);
    assert_eq!(explained.code, Some(0), "{explained:?}");
    assert!(
        explained.stdout.starts_with("tx0/go:sql-query-from-request on main.go: ")
            && explained.stdout.contains(
                "tx0 hook checks with the profile `agent` of [hook] (line 4 of tx0.toml): the rule does not run there\n"
            )
            && explained.stdout.contains("the deepest that run is project"),
        "{}",
        explained.stdout
    );
    let same = project.tx0(&["explain", "tx0/ts:nan-equality-test", "src/a.ts"]);
    assert!(same.stdout.contains("the rule runs there too\n"), "{}", same.stdout);
    project.write("tx0.toml", "[hook]\nprofile = \"fast\"\n");
    let bad = project.tx0(&["check", "src/a.ts"]);
    assert_eq!(bad.code, Some(2), "{bad:?}");
    assert!(
        bad.stderr.contains("unknown profile `fast`, expected one of agent, ci, audit or none"),
        "{bad:?}"
    );
}

#[test]
fn a_fix_that_keeps_the_behaviour_is_safe_in_any_tier() {
    // `0644` and `0o644` are the same number; the rule is in tier all, and its fix needs no
    // `--unsafe`. Safety is about what the code does after the fix, not about the tier.
    let project = Project::new();
    project.write("go.mod", "module m\n\ngo 1.21\n");
    let go = "package p\n\nimport \"os\"\n\nfunc f() error {\n\treturn os.WriteFile(\"x\", nil, 0644)\n}\n";
    project.write("p.go", go);
    let run = project.tx0(&["check", "p.go", "--tier", "all", "--format", "json"]);
    let finding = run
        .stdout
        .lines()
        .map(json)
        .find(|f| str_at(f, "rule") == "tx0/go:legacy-octal-literal")
        .unwrap_or_else(|| panic!("{run:?}"));
    assert_eq!(str_at(&finding, "fix.applicability"), "safe", "{run:?}");
    let fixed = project.tx0(&["fix", "--finding", str_at(&finding, "id")]);
    assert_eq!(fixed.code, Some(0), "{fixed:?}");
    assert!(project.read("p.go").contains("nil, 0o644)"), "{}", project.read("p.go"));
}

#[test]
fn ids_of_a_check_with_another_tier_work_with_explain_fix_and_suppress() {
    let project = Project::new();
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    project.write("q.go", go.replace("func f", "func g"));
    let id_in = |args: &[&str], path: &str| -> String {
        let run = project.tx0(args);
        run.stdout
            .lines()
            .map(json)
            .find(|f| str_at(f, "rule") == "tx0/go:redundant-break" && str_at(f, "path") == path)
            .map_or_else(|| panic!("{run:?}"), |f| str_at(&f, "id").to_owned())
    };
    // The rule is in the tier all: the configuration, the tier default, does not run it.
    let id = id_in(&["check", "--tier", "all", "--format", "json"], "p.go");
    let explained = project.tx0(&["explain", &id]);
    assert_eq!(explained.code, Some(0), "{explained:?}");
    assert!(explained.stdout.contains("tx0/go:redundant-break"), "{}", explained.stdout);
    let fixed = project.tx0(&["fix", "--finding", &id]);
    assert_eq!(fixed.code, Some(0), "{fixed:?}");
    assert!(!project.read("p.go").contains("break"), "{}", project.read("p.go"));
    let id = id_in(&["check", "--profile", "audit", "--tier", "all", "--format", "json"], "q.go");
    let suppressed = project.tx0(&["suppress", &id, "--reason", "kept"]);
    assert_eq!(suppressed.code, Some(0), "{suppressed:?}");
    assert!(project.read("q.go").contains("tx0: ignore[tx0/go:redundant-break]"), "{}", project.read("q.go"));
    // The tool server takes them too.
    project.write("p.go", go);
    let id = id_in(&["check", "--tier", "all", "--format", "json"], "p.go");
    let replies = mcp(&project, &[call(1, "explain", &format!(r#"{{"id":"{id}"}}"#))]);
    let (card, error) = text_of(&replies[0]);
    assert!(!error && card.contains("tx0/go:redundant-break"), "{card}");
}

#[test]
fn a_suppression_of_a_rule_the_hook_does_not_run_is_not_reported() {
    let project = Project::new();
    // The hook leaves out the rules that follow values across files; a suppression of one
    // of them, written for `tx0 check`, matches nothing in the hook's check and is left alone.
    project.write("tx0.toml", "tier = \"recommended\"\n[hook]\nprofile = \"agent\"\n");
    project.write(
        "main.go",
        "package main\n\n// tx0: ignore[tx0/go:sql-query-from-request] reason=\"checked by hand\"\nfunc main() {}\n",
    );
    let run = after(&project, "deep", "main.go", &[]);
    assert!(
        !run.stdout.contains("matches no finding") && !run.stderr.contains("matches no finding"),
        "{run:?}"
    );
    let checked = project.tx0(&["check", "--format", "json"]);
    assert!(checked.stdout.contains("this suppression matches no finding"), "{checked:?}");
}

#[test]
fn a_budget_of_tokens_cuts_the_report_with_one_line_for_the_rest() {
    let project = Project::new();
    let mut go = String::from("package main\n\nfunc main() {\n");
    for i in 0..30 {
        let _ = write!(go, "\tv{i} := {i}\n\tv{i} = v{i}\n\t_ = v{i}\n");
    }
    go.push_str("}\n");
    project.write("main.go", &go);
    let full = project.tx0(&["hook", "main.go"]);
    assert_eq!(full.code, Some(2));
    assert!(full.stderr.starts_with("tx0: 30 new problems"), "{}", full.stderr);
    let small = project.tx0(&["hook", "--budget", "200", "main.go"]);
    assert_eq!(small.code, Some(2));
    let shown = small.stderr.lines().filter(|l| l.contains(" warning tx0/go:self-assignment")).count();
    assert!((1..30).contains(&shown), "{}", small.stderr);
    let mut lines = small.stderr.lines().skip_while(|l| !l.starts_with("+ "));
    let rest = lines.next().expect("a line for the rest");
    assert_eq!(
        rest,
        format!(
            "+ {} not shown ({} warnings): tx0 check --changed --hints --format agent --max-findings 0",
            30 - shown,
            30 - shown
        ),
    );
    // Findings of one rule are counted together, with their lines.
    let group = lines.next().unwrap();
    assert!(
        group.starts_with(&format!("  {} x tx0/go:self-assignment in main.go, lines ", 30 - shown))
            && group.ends_with("-92"),
        "{group}"
    );
    assert!(full.stderr.len() > small.stderr.len() * 3, "the budget keeps the report small");
}

#[test]
fn a_hook_that_finds_no_daemon_starts_one_unless_in_ci() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    let hook = |ci: bool| -> Run {
        let mut command = project.command();
        command.args(["hook", "--timings", "main.go"]).env("TX0_DAEMON_IDLE", "3s");
        if !ci {
            command.env_remove("CI");
        }
        command.output().unwrap().into()
    };
    let answered = |run: &Run| run.stderr.contains("answered by the daemon");
    let in_ci = hook(true);
    assert!(!answered(&in_ci), "{}", in_ci.stderr);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!answered(&hook(true)), "CI starts no daemon");
    let first = hook(false);
    assert_eq!(first.code, Some(2), "the first hook works alone: {first:?}");
    let mut served = None;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let run = hook(true);
        if answered(&run) {
            served = Some(run);
            break;
        }
    }
    let served = served.expect("a daemon answers the next hooks");
    assert_eq!(served.code, first.code);
    let strip = |text: &str| -> String {
        text.lines().filter(|l| !l.contains(" ms") && !l.starts_with("cpu:")).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(strip(&served.stderr), strip(&first.stderr), "the daemon answers as the hook does alone");
    // The daemon ends after its idle time.
    std::thread::sleep(std::time::Duration::from_secs(5));
    assert!(!answered(&hook(true)));
}

#[test]
fn a_daemon_answers_hooks_that_read_their_input_with_options_that_take_values() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    let run = |args: &[&str], input: &str| -> Run {
        use std::io::Write;
        let mut command = project.command();
        command
            .args(args)
            .env("TX0_DAEMON_IDLE", "5s")
            .env_remove("CI")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = command.spawn().unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        child.wait_with_output().unwrap().into()
    };
    let answered = |run: &Run| run.stderr.contains("answered by the daemon");
    // The first hook starts a daemon; the next ones are answered by it.
    let _ = project.tx0_with_input(&["hook", "main.go"], b"");
    let started = run(&["hook", "--timings", "main.go"], "");
    let mut ready = answered(&started);
    for _ in 0..100 {
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        ready = answered(&run(&["hook", "--timings", "main.go"], ""));
    }
    assert!(ready, "a daemon runs");
    let absolute = project.root().join("main.go").display().to_string();
    for event in ["PostToolUse", "AfterTool"] {
        for path in ["main.go", absolute.as_str()] {
            let input = payload(&project, "d", event, path);
            for options in [&["--block", "low"][..], &["--budget", "1500"], &[]] {
                let mut args = vec!["hook", "--timings"];
                args.extend(options);
                let hook = run(&args, &input);
                assert!(answered(&hook), "{event} {path} {options:?}: {hook:?}");
                assert_eq!(hook.code, Some(2), "{event} {path} {options:?}: {hook:?}");
                assert!(
                    hook.stderr.contains("\ntx0: 1 new problem (1 warning) in 1 file\n"),
                    "{event} {path} {options:?}: {hook:?}"
                );
            }
        }
    }
}

/// The JSON of a hook around a shell command in session `session`.
fn shell_payload(project: &Project, session: &str, event: &str, call: &str) -> String {
    format!(
        r#"{{"session_id":"{session}","cwd":{},"hook_event_name":"{event}","tool_name":"Bash","tool_use_id":"{call}","tool_input":{{"command":"sed -i s/a/b/ *.go"}}}}"#,
        Value::String(project.root().display().to_string()).to_json(),
    )
}

#[test]
fn a_new_file_in_new_directories_is_noted_silently() {
    let project = Project::new();
    project.write("main.go", GO_OLD);
    before(&project, "n", "src/neu/tief/datei.go");
    before(&project, "n", "src/neu/tief/datei.go");
    project.write("src/neu/tief/datei.go", GO_OLD);
    let run = after(&project, "n", "src/neu/tief/datei.go", &[]);
    assert_eq!(run.code, Some(2), "everything in a new file is new: {run:?}");
    let plain = project.tx0(&["hook", "--before", "other/new/file.go"]);
    assert_eq!(plain.code, Some(0), "{plain:?}");
    assert!(plain.stderr.is_empty() && plain.stdout.is_empty(), "{plain:?}");
}

#[test]
fn a_broken_configuration_is_told_to_the_agent_in_every_format() {
    let project = Project::new();
    project.write("main.go", GO_OLD);
    project.write("tx0.toml", "tier = 3\n");
    before(&project, "c", "main.go");
    let claude = after(&project, "c", "main.go", &[]);
    assert_eq!(claude.code, Some(0), "{claude:?}");
    let output = json(claude.stdout.trim());
    assert_eq!(str_at(&output, "hookSpecificOutput.hookEventName"), "PostToolUse");
    let context = str_at(&output, "hookSpecificOutput.additionalContext");
    assert!(context.starts_with("tx0 is not checking: tx0.toml: "), "{context}");
    assert!(context.contains("line 1"), "{context}");
    assert!(context.ends_with("fix tx0.toml; `tx0 check` shows whether it can be read\n"), "{context}");

    let gemini = project.tx0_with_input(&["hook"], payload(&project, "c", "AfterTool", "main.go").as_bytes());
    assert_eq!(gemini.code, Some(0), "{gemini:?}");
    let output = json(gemini.stdout.trim());
    assert_eq!(str_at(&output, "hookSpecificOutput.hookEventName"), "AfterTool");
    assert_eq!(str_at(&output, "hookSpecificOutput.additionalContext"), context);

    let plain = project.tx0(&["hook", "main.go"]);
    assert_eq!(plain.code, Some(0), "{plain:?}");
    assert_eq!(plain.stdout, context, "without an event, as text");

    let check = project.tx0(&["check", "main.go"]);
    assert_eq!(check.code, Some(2), "check keeps its exit code: {check:?}");
}

#[test]
fn a_file_that_stops_parsing_gets_a_hint() {
    let project = Project::new();
    before(&project, "p", "a.ts");
    project.write("a.ts", "export function f(a: number) {\n  return a;\n}\n\nexport function g( {\n");
    let run = after(&project, "p", "a.ts", &[]);
    assert_eq!(run.code, Some(0), "{run:?}");
    let output = json(run.stdout.trim());
    let context = str_at(&output, "hookSpecificOutput.additionalContext");
    assert!(
        context.contains(
            "note: a.ts does not parse: syntax error at line 5; findings after it may be missing\n"
        ),
        "{context}"
    );
    // A file that did not parse before the session is not the agent's doing.
    project.write("b.ts", "export function g( {\n");
    before(&project, "p", "b.ts");
    project.write("b.ts", "export function g( {\nconst x = 1;\n");
    let old = after(&project, "p", "b.ts", &[]);
    assert!(!old.stdout.contains("does not parse"), "{old:?}");
}

#[test]
fn files_a_shell_command_changes_are_checked() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    project.write("other.go", "package main\n\nfunc g(n int) int {\n\treturn n\n}\n");
    committed(&project);
    // Changed before the command: not the command's.
    project.write("main.go", GO_OLD.replace("\t_ = x\n", "\t_ = x\n\tu := 1\n\tu = u\n\t_ = u\n"));
    std::thread::sleep(std::time::Duration::from_millis(50));
    let shell = |event: &str, call: &str, extra: &[&str]| -> Run {
        let mut args = vec!["hook"];
        args.extend(extra);
        project.tx0_with_input(&args, shell_payload(&project, "sh", event, call).as_bytes())
    };
    let pre = shell("PreToolUse", "t1", &["--shell", "--before"]);
    assert_eq!(pre.code, Some(0), "{pre:?}");
    assert!(pre.stdout.is_empty() && pre.stderr.is_empty(), "{pre:?}");
    project.write("other.go", "package main\n\nfunc g(n int) int {\n\tn = n\n\treturn n\n}\n");
    let post = shell("PostToolUse", "t1", &["--shell"]);
    assert_eq!(post.code, Some(2), "{post:?}");
    assert!(
        post.stderr.starts_with("tx0: 1 new problem (1 warning) in 1 file\nother.go\n"),
        "{}",
        post.stderr
    );
    assert!(!post.stderr.contains("`u`"), "{}", post.stderr);

    // Without the note of its start, or in another call, nothing is known to be the command's.
    let unknown = shell("PostToolUse", "t2", &["--shell"]);
    assert_eq!(unknown.code, Some(0), "{unknown:?}");
    assert!(unknown.stderr.is_empty() && unknown.stdout.is_empty(), "{unknown:?}");

    // The input alone says it is a shell command; a fix through the shell is told.
    let pre = shell("PreToolUse", "t3", &["--before"]);
    assert_eq!(pre.code, Some(0), "{pre:?}");
    project.write("other.go", "package main\n\nfunc g(n int) int {\n\treturn n\n}\n");
    let fixed = shell("PostToolUse", "t3", &[]);
    assert_eq!(fixed.code, Some(0), "{fixed:?}");
    let context = json(fixed.stdout.trim());
    assert!(
        str_at(&context, "hookSpecificOutput.additionalContext")
            .starts_with("tx0: no new problems\nfixed 1: "),
        "{}",
        fixed.stdout
    );
}

#[test]
fn a_file_moved_by_writing_it_anew_keeps_its_findings() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("old/main.go", GO_OLD);
    committed(&project);
    // Written under the new path while the old one is still there, then the old removed.
    before(&project, "m", "new/main.go");
    project.write("new/main.go", GO_OLD);
    let moved = after(&project, "m", "new/main.go", &[]);
    assert_eq!(moved.code, Some(0), "the old finding is not new: {moved:?}");
    std::fs::remove_file(project.root().join("old/main.go")).unwrap();
    // Without a hook before, the same.
    project.write("other/main.go", GO_OLD);
    let copied = after(&project, "m", "other/main.go", &[]);
    assert_eq!(copied.code, Some(0), "{copied:?}");
    let changed = project.tx0(&["check", "--changed", "--format", "agent"]);
    assert!(!changed.stdout.contains("self-assignment"), "{}", changed.stdout);
}

#[test]
fn files_outside_the_project_and_links_are_left_alone() {
    let project = Project::new();
    project.write("main.go", GO_OLD);
    let scratch = project.outside("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(scratch.join("report.go"), GO_OLD).unwrap();
    let outside = after(&project, "o", &scratch.join("report.go").display().to_string(), &[]);
    assert_eq!(outside.code, Some(0), "{outside:?}");
    assert!(outside.stdout.is_empty() && outside.stderr.is_empty(), "{outside:?}");
    let inside = after(&project, "o", "main.go", &[]);
    assert_eq!(inside.code, Some(2), "a file of the project is checked: {inside:?}");
    // Without a repository, a relative path is relative to where the agent works.
    project.write("src/deep/a.go", GO_OLD);
    let nested = after(&project, "o", "src/deep/a.go", &[]);
    assert!(nested.stderr.contains("\nsrc/deep/a.go\n"), "{}", nested.stderr);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(scratch.join("report.go"), project.root().join("link.go")).unwrap();
        let link = after(&project, "o", "link.go", &[]);
        assert_eq!(link.code, Some(0), "{link:?}");
        assert!(link.stdout.is_empty() && link.stderr.is_empty(), "{link:?}");
    }
}

#[test]
fn hints_are_shown_once_per_session_and_files_not_read_are_named_once() {
    let project = Project::new();
    project.write("tx0.toml", format!("{}\n[packs]\n\"style/*\" = \"all\"\n", common::ALL_TIER));
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    let first = after(&project, "once", "p.go", &[]);
    assert!(first.stdout.contains("redundant-break"), "{first:?}");
    project.write("p.go", go.replace("return x", "return x + 0"));
    let second = after(&project, "once", "p.go", &[]);
    assert_eq!(second.code, Some(0), "{second:?}");
    assert!(!second.stdout.contains("redundant-break"), "shown once: {second:?}");
    let other = after(&project, "other", "p.go", &[]);
    assert!(other.stdout.contains("redundant-break"), "another session sees it: {other:?}");

    project.write("latin.go", b"package p\n\n// caf\xe9\nfunc g() {}\n");
    let latin = after(&project, "once", "latin.go", &[]);
    assert_eq!(latin.code, Some(0), "{latin:?}");
    assert!(latin.stdout.contains("note: latin.go is not valid UTF-8 and was not checked"), "{latin:?}");
    let again = after(&project, "once", "latin.go", &[]);
    assert!(!again.stdout.contains("UTF-8"), "named once: {again:?}");
}

/// A running `tx0 mcp`, for requests one at a time with edits in between.
struct Server {
    child: std::process::Child,
    input: std::process::ChildStdin,
    output: std::io::BufReader<std::process::ChildStdout>,
}

impl Server {
    fn start(project: &Project) -> Self {
        let mut child = project
            .command()
            .arg("mcp")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = std::io::BufReader::new(child.stdout.take().unwrap());
        Self { child, input, output }
    }

    fn send(&mut self, line: &str) -> Value {
        use std::io::{BufRead, Write};
        writeln!(self.input, "{line}").unwrap();
        self.input.flush().unwrap();
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        json(reply.trim())
    }

    fn finish(self) {
        drop(self.input);
        let mut child = self.child;
        assert!(child.wait().unwrap().success());
    }
}

#[test]
fn the_session_of_the_tool_server_starts_when_the_server_starts() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    committed(&project);
    let dirty = GO_OLD.replace("\t_ = x\n", "\t_ = x\n\tu := 1\n\tu = u\n\t_ = u\n");
    project.write("main.go", &dirty);
    let mut server = Server::start(&project);
    server
        .send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    // Edited at once, before any tool is called.
    project.write("main.go", dirty.replace("func main() {\n", "func main() {\n\tw := 3\n\tw = w\n\t_ = w\n"));
    let (text, error) = text_of(&server.send(&call(1, "check_changed", "{}")));
    assert!(!error, "{text}");
    assert!(text.starts_with("tx0: 1 new problem (1 warning) in 1 file"), "{text}");
    assert!(text.contains("`w`") && !text.contains("`u`"), "{text}");
    server.finish();
}

#[test]
fn a_server_started_again_takes_up_the_session() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    committed(&project);
    let mut first = Server::start(&project);
    first.send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    let (nothing, _) = text_of(&first.send(&call(1, "check_changed", "{}")));
    assert!(nothing.starts_with("tx0: no files changed since the session started\n"), "{nothing}");
    // Edited while the first server runs, which then ends, as on a reconnect.
    project.write("zzm/before.go", "package zzm\n\nfunc f(n int) int {\n\tn = n\n\treturn n\n}\n");
    first.finish();
    let mut second = Server::start(&project);
    second
        .send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    let (text, error) = text_of(&second.send(&call(1, "check_changed", "{}")));
    assert!(!error, "{text}");
    assert!(text.starts_with("tx0: 1 new problem (1 warning) in 1 file\nzzm/before.go\n"), "{text}");
    second.finish();
}

/// Sends one message per line to `tx0 mcp` and returns the replies.
fn mcp(project: &Project, lines: &[String]) -> Vec<Value> {
    let input = lines.join("\n") + "\n";
    let run = project.tx0_with_input(&["mcp"], input.as_bytes());
    assert_eq!(run.code, Some(0), "{run:?}");
    run.stdout.lines().map(json).collect()
}

fn call(id: u64, tool: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments}}}}}"#
    )
}

fn text_of(reply: &Value) -> (String, bool) {
    let content = array_at(reply, "result.content");
    (str_at(&content[0], "text").to_owned(), at(reply, "result.isError").as_bool().unwrap())
}

#[test]
fn the_tools_report_fix_explain_and_suppress_what_the_agent_introduced() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_OLD);
    project.write("other.go", "package main\n\nfunc g(n int) int {\n\treturn n\n}\n");
    committed(&project);
    // Changed before the server starts: its finding is not the agent's.
    let dirty = GO_OLD.replace("\t_ = x\n", "\t_ = x\n\tu := 1\n\tu = u\n\t_ = u\n");
    project.write("main.go", &dirty);
    // A field assigned to itself has no fix, which the `fix` calls below rely on.
    let edited =
        "package main\n\nfunc g(t *T) int {\n\tt.n = t.n\n\treturn t.n\n}\n\ntype T struct{ n int }\n";
    // The server records the start of its session; the agent edits while it runs.
    let mut server = Server::start(&project);
    server
        .send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    let (nothing, error) = text_of(&server.send(&call(1, "check_changed", "{}")));
    assert!(!error, "{nothing}");
    assert!(nothing.starts_with("tx0: no files changed since the session started\n"), "{nothing}");
    let status = server.send(&call(2, "status", "{}"));
    assert!(!at(&status, "result.structuredContent.session_head").is_null());

    project.write("other.go", edited);
    let reply = server.send(&call(3, "check_changed", "{}"));
    let (text, error) = text_of(&reply);
    assert!(!error, "{text}");
    assert!(text.starts_with("tx0: 1 new problem (1 warning) in 1 file\nother.go\n"), "{text}");
    assert!(!text.contains("`u`"), "the change from before the session is not the agent's: {text}");
    let findings = array_at(&reply, "result.structuredContent.findings");
    assert_eq!(findings.len(), 1);
    let id = str_at(&findings[0], "id").to_owned();
    assert_eq!(str_at(&findings[0], "certainty"), "high");
    assert_eq!(at(&findings[0], "blocking").as_bool(), Some(true));
    assert!(!str_at(&findings[0], "why").is_empty());
    assert_eq!((u64_at(&findings[0], "line"), u64_at(&findings[0], "column")), (4, 2));
    assert_eq!(str_at(&findings[0], "source"), "\tt.n = t.n");
    assert!(at(&findings[0], "fix").is_null());
    assert!(text.contains(&format!("  {id} 4:2 ")), "the text has the same place: {text}");
    assert_eq!(u64_at(&reply, "result.structuredContent.summary.blocking"), 1);

    // Editing the dirty file now makes its new finding the agent's, the old one not.
    project.write("main.go", dirty.replace("func main() {\n", "func main() {\n\tw := 3\n\tw = w\n\t_ = w\n"));
    let (both, _) = text_of(&server.send(&call(4, "check_changed", "{}")));
    assert!(both.starts_with("tx0: 2 new problems (2 warnings) in 2 files"), "{both}");
    assert!(both.contains("`w`") && !both.contains("`u`"), "{both}");
    server.finish();
    project.write("main.go", &dirty);

    let since = mcp(&project, &[call(1, "check_changed", r#"{"since":"HEAD"}"#)]);
    let (text, _) = text_of(&since[0]);
    assert!(text.starts_with("tx0: 2 new problems"), "since the commit, the dirty file counts: {text}");

    let replies = mcp(
        &project,
        &[
            call(1, "explain", &format!(r#"{{"id":"{id}"}}"#)),
            call(2, "rules_for", r#"{"path":"other.go"}"#),
            call(3, "fix", &format!(r#"{{"id":"{id}","apply":false}}"#)),
            call(4, "fix", &format!(r#"{{"id":"{id}"}}"#)),
            call(5, "rules_for", r#"{"path":"README.md"}"#),
            call(6, "check_changed", r#"{"surprise":true}"#),
        ],
    );
    let (card, error) = text_of(&replies[0]);
    assert!(!error, "{card}");
    assert!(card.starts_with("other.go\n"), "{card}");
    assert!(
        card.contains("    why: ")
            && card.contains("no automatic fix")
            && card.contains("// tx0: ignore[tx0/go:self-assignment]"),
        "{card}"
    );
    assert!(card.lines().count() < 15, "short: {card}");
    let (rules, _) = text_of(&replies[1]);
    assert!(rules.contains("rules run on other.go (go, tier default)"), "{rules}");
    assert!(rules.lines().any(|l| l.starts_with("tx0/go:self-assignment warning high ")), "{rules}");
    assert!(
        !rules.contains("tx0/go:redundant-break"),
        "strict rules do not run in the default tier: {rules}"
    );
    assert_eq!(at(&replies[2], "result.structuredContent.applied").as_bool(), Some(false));
    let skipped = array_at(&replies[3], "result.structuredContent.skipped");
    assert!(str_at(&skipped[0], "reason").starts_with("it has no fix"), "{skipped:?}");
    let (none, _) = text_of(&replies[4]);
    assert!(none.starts_with("no rule runs on README.md"), "{none}");
    // Unknown arguments are left to the schema, which says no more properties.
    let (_, error) = text_of(&replies[5]);
    assert!(!error);

    let listed = mcp(&project, &[r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#.to_owned()]);
    for tool in array_at(&listed[0], "result.tools") {
        let name = str_at(tool, "name");
        assert!(
            tool.get("inputSchema").and_then(|s| s.get("additionalProperties")).and_then(Value::as_bool)
                == Some(false)
                || ["check", "check_text", "rules", "metrics", "coverage", "gate"].contains(&name),
            "{name} has a tight schema"
        );
    }
}

/// `check_changed` gives what its description promises: the place, the line and the fix as
/// a diff, in the structured content as in the text.
#[test]
fn check_changed_gives_the_line_and_the_fix_as_a_diff() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    project.write("p.go", "package p\n\nfunc f(x int) int {\n\treturn x\n}\n");
    committed(&project);
    let mut server = Server::start(&project);
    server
        .send(r#"{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#);
    // The first call waits until the start of the session is recorded.
    server.send(&call(1, "check_changed", "{}"));
    project.write(
        "p.go",
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n",
    );
    let reply = server.send(&call(2, "check_changed", "{}"));
    server.finish();
    let (text, error) = text_of(&reply);
    assert!(!error, "{text}");
    let findings = array_at(&reply, "result.structuredContent.findings");
    let brk = findings.iter().find(|f| str_at(f, "rule") == "tx0/go:redundant-break").expect(&text);
    assert_eq!((u64_at(brk, "line"), u64_at(brk, "column")), (7, 3));
    assert_eq!(str_at(brk, "source"), "\t\tbreak");
    assert_eq!(str_at(brk, "fix.applicability"), "safe");
    assert_eq!(str_at(brk, "fix.diff"), "@@ -7 +6,0 @@\n-\t\tbreak\n");
    assert!(text.contains("-\t\tbreak"), "{text}");
}

#[test]
fn unsafe_fixes_need_consent_and_suppressions_use_the_file_syntax() {
    let project = Project::new();
    project.write("tx0.toml", "tier = \"all\"\n");
    project.write("a.py", "def f(x):\n    x = x\n    return x\n");
    let check = mcp(&project, &[call(1, "check", "{}")]);
    let findings = array_at(&check[0], "result.structuredContent.findings");
    let assign = findings.iter().find(|f| str_at(f, "rule") == "tx0/python:self-assignment").unwrap();
    let id = str_at(assign, "id").to_owned();
    let replies = mcp(&project, &[call(1, "suppress", &format!(r#"{{"id":"{id}","reason":"kept"}}"#))]);
    let (written, error) = text_of(&replies[0]);
    assert!(!error, "{written}");
    assert_eq!(
        str_at(&replies[0], "result.structuredContent.comment"),
        "# tx0: ignore[tx0/python:self-assignment] reason=\"kept\""
    );
    let unsafe_fix =
        findings.iter().find(|f| at(f, "fix").get("applicability").and_then(Value::as_str) == Some("unsafe"));
    if let Some(finding) = unsafe_fix {
        let before = project.read("a.py");
        let id = str_at(finding, "id");
        let replies = mcp(&project, &[call(1, "fix", &format!(r#"{{"id":"{id}"}}"#))]);
        let skipped = array_at(&replies[0], "result.structuredContent.skipped");
        assert_eq!(skipped.len(), 1);
        assert!(str_at(&skipped[0], "reason").contains("unsafe: true"));
        assert_eq!(project.read("a.py"), before);
    }
}

#[test]
fn fix_applies_a_safe_fix_by_default_and_returns_the_diff() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    let check = mcp(&project, &[call(1, "check", "{}")]);
    let findings = array_at(&check[0], "result.structuredContent.findings");
    let id = str_at(&findings[0], "id").to_owned();
    let replies = mcp(
        &project,
        &[call(1, "explain", &format!(r#"{{"id":"{id}"}}"#)), call(2, "fix", &format!(r#"{{"id":"{id}"}}"#))],
    );
    let (card, _) = text_of(&replies[0]);
    assert!(
        card.contains("    -\t\tbreak\n") && card.contains("corrected: the diff above, a safe fix"),
        "{card}"
    );
    assert!(card.contains("certainty: low"), "{card}");
    assert_eq!(at(&replies[1], "result.structuredContent.applied").as_bool(), Some(true));
    assert!(str_at(&replies[1], "result.structuredContent.diff").contains("-\t\tbreak\n"));
    assert!(!project.read("p.go").contains("break"));
}

#[test]
fn init_configures_every_client_with_valid_files_and_runs_twice_without_change() {
    let project = Project::new();
    project.write("AGENTS.md", "# Project\n\nOur rules.\n");
    project.write(
        ".claude/settings.json",
        "{\"model\": \"opus\", \"hooks\": {\"PostToolUse\": [{\"matcher\": \"Bash\", \"hooks\": []}]}}\n",
    );
    let clients = ["claude", "codex", "cursor", "gemini", "copilot", "cline", "windsurf", "zed", "aider"];
    let mut args = vec!["init", "--agents", "--user"];
    for client in clients {
        args.extend(["--client", client]);
    }
    let dry = project.tx0(&[&args[..], &["--dry-run"]].concat());
    assert_eq!(dry.code, Some(0), "{dry:?}");
    assert!(
        dry.stdout.contains("+++ b/.mcp.json") && dry.stdout.ends_with("Nothing was written (--dry-run).\n"),
        "{}",
        dry.stdout
    );
    assert!(!project.root().join(".mcp.json").exists());

    let run = project.tx0(&args);
    assert_eq!(run.code, Some(0), "{run:?}");
    let home = project.outside("home");
    let json_files = [
        project.root().join(".claude/settings.json"),
        project.root().join(".mcp.json"),
        project.root().join(".cursor/mcp.json"),
        project.root().join(".gemini/settings.json"),
        project.root().join(".vscode/mcp.json"),
        project.root().join(".zed/settings.json"),
        home.join(VSCODE_USER).join("globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json"),
        home.join(".codeium/windsurf/mcp_config.json"),
    ];
    for file in &json_files {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let value = json(&text);
        assert!(text.contains("\"mcp\"") || text.contains("tx0 hook"), "{}", file.display());
        assert!(matches!(value, Value::Object(_)), "{}", file.display());
    }
    let claude = json(&project.read(".claude/settings.json"));
    assert_eq!(str_at(&claude, "model"), "opus", "settings are kept");
    let post = array_at(&claude, "hooks.PostToolUse");
    assert_eq!(post.len(), 3);
    assert!(
        post.iter()
            .any(|e| str_at(e, "matcher") == "Bash" && str_at(e, "hooks.0.command") == "tx0 hook --shell"),
        "{post:?}"
    );
    assert_eq!(str_at(&claude, "hooks.PreToolUse.0.hooks.0.command"), "tx0 hook --before");
    assert_eq!(str_at(&json(&project.read(".mcp.json")), "mcpServers.tx0.command"), "tx0");
    assert_eq!(str_at(&json(&project.read(".vscode/mcp.json")), "servers.tx0.type"), "stdio");
    assert_eq!(str_at(&json(&project.read(".zed/settings.json")), "context_servers.tx0.command"), "tx0");
    let gemini = json(&project.read(".gemini/settings.json"));
    assert_eq!(str_at(&gemini, "hooks.AfterTool.0.hooks.0.command"), "tx0 hook");
    assert!(array_at(&gemini, "hooks.AfterTool").iter().any(|e| str_at(e, "matcher") == "run_shell_command"));

    let codex = std::fs::read_to_string(home.join(".codex/config.toml")).unwrap();
    let document = tx0_toml::parse(&codex).expect("valid TOML");
    assert!(document.get("mcp_servers.tx0.command").is_ok(), "{codex}");

    let aider = project.read(".aider.conf.yml");
    assert_eq!(aider, "lint-cmd:\n  - \"tx0 hook\"\nauto-lint: true\nread:\n  - AGENTS.md\n");
    for line in aider.lines() {
        assert!(line.starts_with("  - ") || (line.contains(':') && !line.starts_with(' ')), "YAML: {line}");
    }

    let agents = project.read("AGENTS.md");
    assert!(
        agents.starts_with("# Project\n\nOur rules.\n\n<!-- tx0:begin -->\n## Static analysis with tx0\n"),
        "{agents}"
    );
    assert!(agents.contains("check_changed") && agents.ends_with("<!-- tx0:end -->\n"), "{agents}");
    let cursor = project.read(".cursor/rules/tx0.mdc");
    assert!(
        cursor.starts_with("---\ndescription: Static analysis with tx0\nalwaysApply: true\n---\n"),
        "{cursor}"
    );
    assert!(project.read("CLAUDE.md").contains("## Static analysis with tx0"));
    // the markers around the block are not read as suppressions
    let check = project.tx0(&["check", "--tier", "all", "--format", "json", "AGENTS.md", "CLAUDE.md"]);
    assert!(!check.stdout.contains("tx0/core:suppression"), "{}", check.stdout);

    let again = project.tx0(&args);
    assert_eq!(again.code, Some(0));
    assert!(!again.stdout.contains("\ncreated ") && !again.stdout.contains("\nchanged "), "{}", again.stdout);
    assert!(again.stdout.contains("already set up: "), "{}", again.stdout);
}

#[test]
fn init_detects_clients_and_leaves_the_home_directory_alone_by_default() {
    let project = Project::new();
    let home = project.outside("home");
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    std::fs::create_dir_all(project.root().join(".cursor")).unwrap();
    let run: Run = project.command().args(["init", "--agents"]).env("PATH", "").output().unwrap().into();
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains(" · Codex CLI, Cursor\n"), "{}", run.stdout);
    assert!(
        run.stdout.contains(
            "~/.codex/config.toml is outside the repository and applies to every project; run `tx0 init --agents --user` to add the tool server `tx0 mcp` there"
        ),
        "{}",
        run.stdout
    );
    assert!(!home.join(".codex/config.toml").exists());
    assert!(project.root().join(".cursor/mcp.json").exists());
    assert!(project.root().join("AGENTS.md").exists());

    let unknown = project.tx0(&["init", "--agents", "--client", "vim"]);
    assert_eq!(unknown.code, Some(2));
    assert!(unknown.stderr.contains("unknown client `vim`"), "{}", unknown.stderr);

    let bare = Project::new();
    let none: Run = bare.command().args(["init", "--agents"]).env("PATH", "").output().unwrap().into();
    assert!(none.stdout.contains("no coding agent found; name one with --client"), "{}", none.stdout);
    let commented = Project::new();
    commented.write(".zed/settings.json", "{\n  // my settings\n  \"theme\": \"One\"\n}\n");
    let kept = commented.tx0(&["init", "--agents", "--client", "zed"]);
    assert_eq!(kept.code, Some(0), "{kept:?}");
    let zed = commented.read(".zed/settings.json");
    assert!(zed.contains("// my settings") && zed.contains("\"context_servers\""), "{zed}");
    let broken = Project::new();
    broken.write(".zed/settings.json", "{ \"theme\": ");
    let left = broken.tx0(&["init", "--agents", "--client", "zed"]);
    assert!(left.stdout.contains("is not valid JSON"), "{}", left.stdout);
    assert!(left.stdout.contains("\"context_servers\""), "what to add by hand: {}", left.stdout);
    assert_eq!(broken.read(".zed/settings.json"), "{ \"theme\": ");
}
