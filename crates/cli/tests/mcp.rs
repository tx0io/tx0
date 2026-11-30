//! `tx0 mcp` over standard input and output, as a coding agent drives it.

mod common;

use common::{Project, array_at, at, json, str_at, u64_at};
use tx0_json::Value;

/// The tools, in the order the server lists them.
const TOOLS: [&str; 12] = [
    "check_changed",
    "rules_for",
    "check",
    "check_text",
    "fix",
    "explain",
    "suppress",
    "rules",
    "status",
    "metrics",
    "coverage",
    "gate",
];

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";

/// Sends one message per line and returns the replies, one per line.
fn session(project: &Project, args: &[&str], lines: &[&str]) -> Vec<Value> {
    let input = lines.join("\n") + "\n";
    let run = project.tx0_with_input(args, input.as_bytes());
    assert_eq!(run.code, Some(0), "{run:?}");
    run.stdout.lines().map(json).collect()
}

fn call(id: u64, tool: &str, arguments: &str) -> String {
    format!(
        r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{tool}","arguments":{arguments}}}}}"#
    )
}

/// The text of a tool result and whether it is an error.
fn result_text(reply: &Value) -> (String, bool) {
    let content = array_at(reply, "result.content");
    assert_eq!(content.len(), 1);
    assert_eq!(str_at(&content[0], "type"), "text");
    (str_at(&content[0], "text").to_owned(), at(reply, "result.isError").as_bool().unwrap())
}

fn is_id(text: &str) -> bool {
    tx0_diagnostics::is_well_formed(text)
}

#[test]
fn an_agent_initializes_lists_and_calls_the_tools() {
    let project = Project::new();
    project.write("src/main.go", GO_BAD);
    project.write("lib/b.py", "def f(x):\n    return x or x\n");
    project.write("tx0.toml", "[rules]\n\"tx0/python:identical-operands\" = \"error\"\n");
    let replies = session(
        &project,
        &["mcp"],
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
            &call(4, "check", "{}"),
            &call(5, "check", r#"{"paths":["src/"]}"#),
            &call(6, "rules", r#"{"path":"lib/b.py"}"#),
            &call(7, "rules", "{}"),
            &call(8, "explain", r#"{"rule":"tx0/python:identical-operands","path":"lib/b.py"}"#),
            &call(9, "check", r#"{"level":"error"}"#),
        ],
    );
    assert_eq!(replies.len(), 9, "no reply to the notification");
    for (reply, id) in replies.iter().zip(1..) {
        assert_eq!(str_at(reply, "jsonrpc"), "2.0");
        assert_eq!(at(reply, "id").as_u64(), Some(id));
    }

    assert_eq!(str_at(&replies[0], "result.protocolVersion"), "2024-11-05");
    assert_eq!(str_at(&replies[0], "result.serverInfo.name"), "tx0");
    assert!(at(&replies[0], "result.capabilities.tools").as_object().is_some());
    assert!(str_at(&replies[0], "result.instructions").contains("check_changed"));
    assert!(at(&replies[1], "result").as_object().unwrap().is_empty());

    let tools = array_at(&replies[2], "result.tools");
    let names: Vec<&str> = tools.iter().map(|t| str_at(t, "name")).collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        assert_eq!(str_at(tool, "inputSchema.type"), "object");
        assert!(!str_at(tool, "description").is_empty());
        let structured =
            ["check_changed", "rules_for", "check", "check_text", "fix"].contains(&str_at(tool, "name"));
        assert_eq!(tool.get("outputSchema").is_some(), structured, "{}", str_at(tool, "name"));
    }
    assert_eq!(str_at(&tools[2], "inputSchema.properties.paths.type"), "array");
    assert_eq!(str_at(&tools[2], "inputSchema.properties.changed.type"), "boolean");
    assert_eq!(str_at(&tools[2], "inputSchema.properties.max_findings.type"), "integer");
    let required: Vec<&str> =
        array_at(&tools[6], "inputSchema.required").iter().map(|r| r.as_str().unwrap()).collect();
    assert_eq!(required, ["id", "reason"]);

    let (all, error) = result_text(&replies[3]);
    assert!(!error);
    assert!(
        all.starts_with(
            "tx0: 2 findings (1 error, 1 warning) in 2 files; gate failed: findings 2 > 0\nlib/b.py\n"
        ),
        "{all}"
    );
    assert_eq!(u64_at(&replies[3], "result.structuredContent.summary.findings"), 2);
    assert_eq!(u64_at(&replies[3], "result.structuredContent.summary.errors"), 1);
    assert_eq!(at(&replies[3], "result.structuredContent.summary.gate.passed").as_bool(), Some(false));
    let findings = array_at(&replies[3], "result.structuredContent.findings");
    let paths: Vec<&str> = findings.iter().map(|f| str_at(f, "path")).collect();
    assert_eq!(paths, ["lib/b.py", "src/main.go"]);
    assert_eq!(str_at(&findings[0], "severity"), "error", "tx0.toml applies");
    assert_eq!((u64_at(&findings[0], "line"), u64_at(&findings[0], "column")), (2, 12));
    let id = str_at(&findings[0], "id");
    assert!(is_id(id) && all.contains(&format!("  {id} 2:12 error tx0/python:identical-operands")));

    let (scoped, _) = result_text(&replies[4]);
    assert!(scoped.starts_with("tx0: 1 finding (1 warning) in 1 file;"), "{scoped}");
    assert!(scoped.contains("\nsrc/main.go\n"));

    let (rules, _) = result_text(&replies[5]);
    let rule = rules
        .lines()
        .map(json)
        .find(|r| str_at(r, "id") == "tx0/python:identical-operands")
        .expect("the rule is listed");
    assert_eq!(at(&rule, "runs").as_bool(), Some(true));
    assert_eq!(str_at(&rule, "tier"), "default");
    let go_rule = rules.lines().map(json).find(|r| str_at(r, "id") == "tx0/go:self-assignment").unwrap();
    assert_eq!(at(&go_rule, "runs").as_bool(), Some(false), "a Go rule does not run on a Python file");
    let (unscoped, _) = result_text(&replies[6]);
    assert!(unscoped.lines().map(json).all(|r| r.get("runs").is_none()));

    let (explain, _) = result_text(&replies[7]);
    assert!(explain.starts_with("tx0/python:identical-operands\nfinds: "), "{explain}");
    assert!(
        explain.ends_with("tx0/python:identical-operands on lib/b.py: error\n  the rule is in tier `default`, the project uses `default` (by default)\n  `tx0/python:identical-operands` in [rules] (line 2)\n"),
        "{explain}"
    );

    let (errors, _) = result_text(&replies[8]);
    assert!(errors.starts_with("tx0: 1 finding (1 error) in 1 file;"), "{errors}");
}

#[test]
fn the_edit_loop_checks_fixes_and_suppresses_by_id() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let go = "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tx = x\n\treturn x\n}\n";
    project.write("p.go", go);
    let unsaved = go.replace("\tx = x\n", "\tx = x\n\ty := 2\n\ty = y\n\t_ = y\n");
    let first = session(
        &project,
        &["mcp"],
        &[
            &call(1, "check", r#"{"delta":true}"#),
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"check_text","arguments":{{"path":"p.go","text":{}}}}}}}"#,
                Value::String(unsaved.clone()).to_json()
            ),
            &call(3, "status", "{}"),
        ],
    );
    let findings = array_at(&first[0], "result.structuredContent.findings");
    assert_eq!(findings.len(), 2, "{}", result_text(&first[0]).0);
    let brk = findings.iter().find(|f| str_at(f, "rule") == "tx0/go:redundant-break").unwrap();
    let assign = findings.iter().find(|f| str_at(f, "rule") == "tx0/go:self-assignment").unwrap();
    assert_eq!(str_at(brk, "fix.applicability"), "safe");
    assert_eq!(str_at(brk, "fix.diff"), "@@ -7 +6,0 @@\n-\t\tbreak\n");
    assert_eq!(str_at(brk, "status"), "new", "nothing was checked before");
    let (brk, assign) = (str_at(brk, "id").to_owned(), str_at(assign, "id").to_owned());

    let (text, _) = result_text(&first[1]);
    assert!(text.starts_with("tx0: 3 findings"), "the unsaved content is checked: {text}");
    assert_eq!(project.read("p.go"), go, "check_text writes nothing");
    let ids: Vec<&str> =
        array_at(&first[1], "result.structuredContent.findings").iter().map(|f| str_at(f, "id")).collect();
    assert!(
        ids.contains(&brk.as_str()) && ids.contains(&assign.as_str()),
        "ids are the same for the same code"
    );

    let (status, _) = result_text(&first[2]);
    assert!(
        status.contains("last check: 0 errors, 2 warnings, 0 notes; gate failed: findings 2 > 0"),
        "{status}"
    );

    let second = session(
        &project,
        &["mcp"],
        &[
            &call(1, "fix", &format!(r#"{{"ids":["{brk}"],"apply":false}}"#)),
            &call(2, "fix", &format!(r#"{{"id":"{brk}"}}"#)),
            &call(3, "suppress", &format!(r#"{{"id":"{assign}","reason":"kept on purpose"}}"#)),
            &call(4, "check", r#"{"delta":true}"#),
            &call(5, "explain", &format!(r#"{{"id":"{brk}"}}"#)),
            &call(6, "fix", r#"{"ids":["ffff0000"]}"#),
            &call(7, "suppress", &format!(r#"{{"id":"{assign}","reason":"say \"no\""}}"#)),
        ],
    );
    let (preview, error) = result_text(&second[0]);
    assert!(!error, "{preview}");
    assert!(preview.starts_with("1 fix would be applied; call again without apply: false"), "{preview}");
    assert!(preview.contains("--- a/p.go\n+++ b/p.go\n"), "{preview}");
    assert_eq!(at(&second[0], "result.structuredContent.applied").as_bool(), Some(false));
    assert_eq!(at(&second[1], "result.structuredContent.applied").as_bool(), Some(true));
    assert_eq!(array_at(&second[1], "result.structuredContent.ids")[0].as_str(), Some(brk.as_str()));
    assert!(!project.read("p.go").contains("break"));

    assert_eq!(
        str_at(&second[2], "result.structuredContent.comment"),
        "// tx0: ignore[tx0/go:self-assignment] reason=\"kept on purpose\""
    );
    assert!(
        project
            .read("p.go")
            .contains("\t// tx0: ignore[tx0/go:self-assignment] reason=\"kept on purpose\"\n\tx = x\n")
    );

    let (after, _) = result_text(&second[3]);
    assert!(
        after.starts_with("tx0: no findings; since the last run 0 new, 2 fixed; gate passed\n"),
        "{after}"
    );
    assert_eq!(array_at(&second[3], "result.structuredContent.fixed").len(), 2);

    let (gone, error) = result_text(&second[4]);
    assert!(error, "a fixed finding has no card: {gone}");
    assert!(gone.contains("run `tx0 check` to see the current ids"), "{gone}");
    let (unknown, error) = result_text(&second[5]);
    assert!(error && unknown.contains("no current finding has the id `ffff0000`"), "{unknown}");
    let (quoted, error) = result_text(&second[6]);
    assert!(error && quoted.contains("without double quotes"), "{quoted}");
}

#[test]
fn a_check_sees_files_changed_since_the_last_call() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    project.write("q.go", "package p\n");
    // The id comes from a check before the session, so the fix can name it.
    let listed = project.tx0(&["check", "--format", "json"]).stdout;
    let id = tx0_json::parse(listed.lines().next().unwrap()).unwrap();
    let id = id.get("id").and_then(Value::as_str).unwrap().to_owned();
    let fix = format!(r#"{{"ids":["{id}"],"apply":true}}"#);
    let replies = session(
        &project,
        &["mcp"],
        &[
            &call(1, "check", "{}"),
            &call(2, "fix", &fix),
            &call(3, "check", "{}"),
            &call(4, "check", r#"{"paths":["p.go"]}"#),
        ],
    );
    let count = |i: usize| u64_at(&replies[i], "result.structuredContent.summary.findings");
    assert_eq!(count(0), 1, "{}", result_text(&replies[0]).0);
    assert!(!project.read("p.go").contains("break"));
    assert_eq!(count(2), 0, "the fix written between the calls is seen: {}", result_text(&replies[2]).0);
    assert_eq!(count(3), 0, "{}", result_text(&replies[3]).0);
}

#[test]
fn bad_calls_are_answered_with_errors() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let replies = session(
        &project,
        &["mcp", project.root().to_str().unwrap()],
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call"}"#,
            &call(3, "frobnicate", "{}"),
            &call(4, "explain", "{}"),
            &call(5, "explain", r#"{"rule":"tx0/go:nope","path":"main.go"}"#),
            r#"{"jsonrpc":"2.0","id":6,"method":"resources/list"}"#,
            "not json",
            r#"{"jsonrpc":"2.0","id":7}"#,
            r#"{"jsonrpc":"2.0","id":8,"result":{}}"#,
            "",
        ],
    );
    assert_eq!(str_at(&replies[0], "result.protocolVersion"), "2025-06-18", "the newest one we speak");
    let code = |reply: &Value| at(reply, "error.code").as_i64().unwrap();
    assert_eq!(code(&replies[1]), -32_602);
    assert_eq!(code(&replies[2]), -32_602);
    assert!(str_at(&replies[2], "error.message").contains("frobnicate"));

    let (missing, error) = result_text(&replies[3]);
    assert!(error, "failures of a tool are results");
    assert_eq!(missing, "give `rule` (such as tx0/go:self-assignment) or `id` (of a finding)");
    let (unknown, error) = result_text(&replies[4]);
    assert!(error);
    assert!(unknown.starts_with("no rule `tx0/go:nope` is installed"), "{unknown}");

    assert_eq!(code(&replies[5]), -32_601);
    assert_eq!(code(&replies[6]), -32_700);
    assert!(at(&replies[6], "id").is_null());
    assert_eq!(code(&replies[7]), -32_600);
    assert_eq!(replies.len(), 8, "responses from the client and blank lines get no reply");
}

#[test]
fn tool_failures_from_the_configuration_are_reported_to_the_agent() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    project.write("tx0.toml", "tier = \"bogus\"\n");
    let replies = session(&project, &["mcp"], &[&call(1, "check", "{}"), &call(2, "rules", "{}")]);
    for reply in &replies {
        let (text, error) = result_text(reply);
        assert!(error);
        assert!(text.contains("unknown tier `bogus`"), "{text}");
        assert!(!text.ends_with('\n'));
    }
}

#[test]
fn a_missing_root_fails_at_start() {
    let project = Project::new();
    let missing = project.outside("missing");
    let run = project.tx0_with_input(&["mcp", missing.to_str().unwrap()], b"");
    assert_eq!(run.code, Some(3));
    assert!(run.stderr.starts_with(&format!("tx0: {}", missing.display())), "{}", run.stderr);
}

#[test]
fn fix_without_ids_changes_nothing() {
    let project = Project::new();
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("tx0.toml", common::ALL_TIER);
    project.write("p.go", go);
    let replies = session(
        &project,
        &["mcp"],
        &[&call(1, "fix", r#"{"ids":[],"apply":true}"#), &call(2, "fix", r#"{"apply":true}"#)],
    );
    for reply in &replies {
        let (text, error) = result_text(reply);
        assert!(error, "{text}");
        assert!(text.contains("name the finding to fix"), "{text}");
    }
    assert_eq!(project.read("p.go"), go);
}

#[test]
fn paths_that_name_nothing_are_errors_and_links_to_the_tree_are_followed() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let replies = session(&project, &["mcp"], &[&call(1, "check", r#"{"paths":["does/not/exist.go"]}"#)]);
    let (text, error) = result_text(&replies[0]);
    assert!(error, "{text}");
    assert!(text.contains("`does/not/exist.go` is not in the tree"), "{text}");

    #[cfg(unix)]
    {
        let link = project.outside("link");
        std::os::unix::fs::symlink(project.root(), &link).unwrap();
        let through = link.join("main.go");
        let arguments =
            format!(r#"{{"paths":[{}]}}"#, Value::String(through.display().to_string()).to_json());
        let replies = session(&project, &["mcp"], &[&call(1, "check", &arguments)]);
        let (text, error) = result_text(&replies[0]);
        assert!(!error, "{text}");
        assert!(text.starts_with("tx0: 1 finding"), "{text}");
    }
}

#[test]
fn without_a_path_the_root_is_found_as_for_the_cli() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    project.write("pkg/main.go", GO_BAD);
    let input = format!("{}\n", call(1, "status", "{}"));
    let output = project
        .command()
        .current_dir(project.root().join("pkg"))
        .arg("mcp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write as _;
            child.stdin.take().unwrap().write_all(input.as_bytes())?;
            child.wait_with_output()
        })
        .unwrap();
    let reply = json(String::from_utf8(output.stdout).unwrap().lines().next().unwrap());
    let (status, _) = result_text(&reply);
    assert!(status.contains(&format!("on {}", project.root().display())), "{status}");
    assert!(status.contains("tier all"), "{status}");

    let home = project.outside("home");
    let run = project.command().current_dir(&home).arg("mcp").output().unwrap();
    assert_eq!(run.status.code(), Some(2), "{run:?}");
    assert!(String::from_utf8_lossy(&run.stderr).contains("is not a project"), "{run:?}");
}

/// Content with thousands of findings gives the first ones and the count, as `check` does,
/// and a fix on a very long line leaves its diff out with a pointer to the command.
#[test]
fn unsaved_content_with_many_findings_is_reported_within_a_limit() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let mut go = String::from("package p\n\nfunc f(x int) int {\n");
    for _ in 0..300 {
        go.push_str("\tx = x\n");
    }
    go.push_str("\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\tcase 2:\n\t\tx--\n\t\tbreak // ");
    go.push_str(&"a".repeat(5000));
    go.push_str("\n\t}\n");
    go.push_str("\treturn x\n}\n");
    let text = |arguments: &str| {
        let replies = session(
            &project,
            &["mcp"],
            &[&format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"check_text","arguments":{{"path":"p.go","text":{}{arguments}}}}}}}"#,
                Value::String(go.clone()).to_json()
            )],
        );
        replies.into_iter().next().unwrap()
    };
    let reply = text("");
    let findings = array_at(&reply, "result.structuredContent.findings");
    assert_eq!(findings.len(), 50, "{}", result_text(&reply).0);
    let (report, _) = result_text(&reply);
    assert!(report.contains("not shown (--max-findings 50)"), "{report}");

    let all = text(r#","max_findings":0"#);
    let findings = array_at(&all, "result.structuredContent.findings");
    assert!(findings.len() > 300, "{}", findings.len());
    let breaks: Vec<&Value> =
        findings.iter().filter(|f| str_at(f, "rule") == "tx0/go:redundant-break").collect();
    assert_eq!(breaks.len(), 2);
    assert_eq!(
        str_at(breaks[0], "fix.diff"),
        "@@ -307 +306,0 @@\n-\t\tbreak\n",
        "a short line keeps its diff"
    );
    assert!(at(breaks[0], "fix").get("diff_omitted").is_none());
    assert_eq!(str_at(breaks[1], "fix.diff"), "");
    let omitted = str_at(breaks[1], "fix.diff_omitted");
    let id = str_at(breaks[1], "id");
    assert_eq!(omitted, format!("lines too long to show; tx0 fix --finding {id} --dry-run --diff"));
}

#[test]
fn the_short_id_of_copies_is_refused_and_the_longer_ids_name_one_copy_each() {
    let project = Project::new();
    project.write("tx0.toml", "");
    project.write("a/main.go", GO_BAD);
    project.write("b/main.go", GO_BAD);
    let ids_of = |reply: &Value| -> Vec<String> {
        array_at(reply, "result.structuredContent.findings")
            .iter()
            .map(|f| str_at(f, "id").to_owned())
            .collect()
    };
    let checks = session(
        &project,
        &["mcp"],
        &[&call(1, "check", r#"{"paths":["a/main.go"]}"#), &call(2, "check", r#"{"paths":["b/main.go"]}"#)],
    );
    let (short, also) = (ids_of(&checks[0]), ids_of(&checks[1]));
    assert_eq!(short, also, "each copy alone has the short id");
    let short = &short[0];
    let refused = session(
        &project,
        &["mcp"],
        &[
            &call(1, "explain", &format!(r#"{{"id":"{short}"}}"#)),
            &call(2, "fix", &format!(r#"{{"id":"{short}"}}"#)),
            &call(3, "fix", &format!(r#"{{"ids":["{short}"]}}"#)),
            &call(4, "suppress", &format!(r#"{{"id":"{short}","reason":"test"}}"#)),
        ],
    );
    for reply in &refused {
        let (text, error) = result_text(reply);
        assert!(error, "{text}");
        assert!(text.contains("matches several findings"), "{text}");
        assert!(text.contains("in a/main.go)") && text.contains("in b/main.go)"), "{text}");
    }
    assert_eq!(project.read("a/main.go"), GO_BAD);
    assert_eq!(project.read("b/main.go"), GO_BAD);

    let whole = session(&project, &["mcp"], &[&call(1, "check", "{}")]);
    let long = ids_of(&whole[0]);
    assert_eq!(long.len(), 2);
    assert!(long.iter().all(|id| id.len() == tx0_diagnostics::ID_LENGTH + tx0_diagnostics::PATH_SYMBOLS));
    let done = session(
        &project,
        &["mcp"],
        &[
            &call(1, "explain", &format!(r#"{{"id":"{}"}}"#, long[0])),
            &call(2, "suppress", &format!(r#"{{"id":"{}","reason":"test"}}"#, long[1])),
        ],
    );
    let (card, error) = result_text(&done[0]);
    assert!(!error && card.contains("a/main.go"), "{card}");
    let (_, error) = result_text(&done[1]);
    assert!(!error);
    assert_eq!(project.read("a/main.go"), GO_BAD);
    assert_ne!(project.read("b/main.go"), GO_BAD);
}
