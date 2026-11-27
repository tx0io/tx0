//! `tx0 mcp` over standard input and output, as a coding agent drives it.

mod common;

use common::{Project, array_at, at, json, str_at};
use tx0_json::Value;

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

#[test]
fn an_agent_initializes_lists_and_calls_the_tools() {
    let project = Project::new();
    project.write("src/main.go", GO_BAD);
    project.write("lib/b.py", "def f(x):\n    x = x\n    return x\n");
    project.write("tx0.toml", "[rules]\n\"tx0/python:self-assignment\" = \"error\"\n");
    let replies = session(
        &project,
        &["mcp"],
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
            &call(4, "check", "{}"),
            &call(5, "check", r#"{"path":"src/"}"#),
            &call(6, "rules", r#"{"path":"lib/b.py"}"#),
            &call(7, "rules", "{}"),
            &call(8, "explain", r#"{"rule":"tx0/python:self-assignment","path":"lib/b.py"}"#),
            &call(9, "check", "{}"),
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
    assert!(at(&replies[1], "result").as_object().unwrap().is_empty());

    let tools = array_at(&replies[2], "result.tools");
    let names: Vec<&str> = tools.iter().map(|t| str_at(t, "name")).collect();
    assert_eq!(names, ["check", "rules", "explain"]);
    for tool in tools {
        assert_eq!(str_at(tool, "inputSchema.type"), "object");
        assert!(!str_at(tool, "description").is_empty());
    }
    let required: Vec<&str> =
        array_at(&tools[2], "inputSchema.required").iter().map(|r| r.as_str().unwrap()).collect();
    assert_eq!(required, ["rule", "path"]);

    let (all, error) = result_text(&replies[3]);
    assert!(!error);
    let lines: Vec<&str> = all.lines().collect();
    assert_eq!(lines.len(), 3, "{all}");
    let paths: Vec<String> = lines[..2].iter().map(|l| str_at(&json(l), "path").to_owned()).collect();
    assert_eq!(paths, ["lib/b.py", "src/main.go"]);
    assert_eq!(str_at(&json(lines[0]), "severity"), "error", "tx0.toml applies");
    assert_eq!(lines[2], "2 findings; 2 files checked, 0 from the cache");

    let (scoped, _) = result_text(&replies[4]);
    assert!(scoped.ends_with("1 findings; 2 files checked, 2 from the cache\n"), "{scoped}");
    assert!(scoped.contains("\"path\":\"src/main.go\""));

    let (rules, _) = result_text(&replies[5]);
    let rule = rules
        .lines()
        .map(json)
        .find(|r| str_at(r, "id") == "tx0/python:self-assignment")
        .expect("the rule is listed");
    assert_eq!(at(&rule, "runs").as_bool(), Some(true));
    assert_eq!(str_at(&rule, "tier"), "default");
    let go_rule = rules.lines().map(json).find(|r| str_at(r, "id") == "tx0/go:self-assignment").unwrap();
    assert_eq!(at(&go_rule, "runs").as_bool(), Some(false), "a Go rule does not run on a Python file");
    let (unscoped, _) = result_text(&replies[6]);
    assert!(unscoped.lines().map(json).all(|r| r.get("runs").is_none()));

    let (explain, _) = result_text(&replies[7]);
    assert_eq!(
        explain,
        "tx0/python:self-assignment on lib/b.py: error\n  the rule is in tier `default`, the project uses `default` (by default)\n  `tx0/python:self-assignment` in [rules] (line 2)\n"
    );

    let (again, _) = result_text(&replies[8]);
    assert!(again.ends_with("2 findings; 2 files checked, 2 from the cache\n"), "{again}");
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
            &call(4, "explain", r#"{"rule":"tx0/go:self-assignment"}"#),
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
    assert_eq!(missing, "`rule` and `path` are required");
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
    assert_eq!(run.code, Some(1));
    assert!(run.stderr.starts_with(&format!("tx0: {}", missing.display())), "{}", run.stderr);
}
