//! `tx0 gate` and the `gate` tool, run as the built binary on a repository.

mod common;

use common::{Project, array_at, at, have_git, json, str_at, u64_at};

const BASE: &str = "package main\n\nfunc F(a int) int {\n\tif a > 0 {\n\t\treturn 1\n\t}\n\treturn 0\n}\n";

/// Lines 10 to 18 are new: a function with complexity 4 and a self-assignment.
const ADDED: &str = "\nfunc G(a, b int) int {\n\tif a > 0 && b > 0 || a < b {\n\t\treturn 1\n\t}\n\tx := 1\n\tx = x\n\treturn x\n}\n";

const CONFIG: &str = "[gate]
errors = 0

[gate.new]
warnings = 0
coverage = 80
complexity = 3
duplication = 5

[gate.overall]
complexity = 10
coverage = 50.5
duplication = 10

[coverage]
reports = [\"lcov.info\"]
";

const LCOV: &str = "SF:main.go\nDA:3,1\nDA:4,1\nDA:5,1\nDA:7,0\nDA:11,1\nDA:12,0\nDA:14,0\nend_of_record\n";

fn repository(project: &Project, config: &str) {
    project.write("main.go", BASE);
    project.write("tx0.toml", config);
    project.git(&["init", "-q"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);
}

#[test]
fn the_gate_reports_each_condition_on_new_code_and_overall() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    repository(&project, CONFIG);
    project.write("main.go", format!("{BASE}{ADDED}"));
    project.write("lcov.info", LCOV);
    let run = project.tx0(&["gate", "--changed"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    let out = &run.stdout;
    assert!(out.contains("new code since HEAD: 9 lines in 1 file"), "{out}");
    assert!(
        out.contains("  ok    new errors 0 <= 0\n  FAIL  new warnings 1 > 0  (findings that are new against the last commit, at every level and certainty)\n          main.go:15 warning tx0/go:self-assignment: "),
        "a failing condition on findings lists them: {out}"
    );
    assert!(out.contains("  FAIL  new coverage 33.33% < 80%  (1 of 3 coverable lines)"), "{out}");
    assert!(out.contains("lines 12, 14 not covered"), "{out}");
    assert!(out.contains("  FAIL  new complexity 4 > 3"), "{out}");
    assert!(out.contains("main.go:10 G has complexity 4"), "{out}");
    assert!(out.contains("  ok    new duplication 0% <= 5%"), "{out}");
    assert!(out.contains("  ok    overall complexity 4 <= 10"), "{out}");
    assert!(out.contains("  ok    overall coverage 57.14% >= 50.5%"), "{out}");
    assert!(out.ends_with("gate failed: 3 of 8 conditions\n"), "{out}");
    assert!(run.stderr.is_empty(), "{}", run.stderr);

    let agent = project.tx0(&["gate", "--changed", "--format", "agent"]).stdout;
    assert!(
        agent.starts_with(
            "tx0 gate: failed: 3 of 8 conditions; new warnings 1 > 0; new complexity 4 > 3; new coverage 33.33% < 80%\n"
        ),
        "{agent}"
    );
    assert!(agent.contains("  complexity: main.go:10 G has complexity 4\n"), "{agent}");
    assert!(agent.contains("  warnings: main.go:15 warning tx0/go:self-assignment: "), "{agent}");
    assert!(agent.ends_with("next: tx0 check --since HEAD --format agent\n"), "{agent}");

    let report = json(&project.tx0(&["gate", "--changed", "--format", "json"]).stdout);
    assert_eq!(at(&report, "passed").as_bool(), Some(false));
    assert_eq!(str_at(&report, "since"), "HEAD");
    assert_eq!(u64_at(&report, "new_code.lines"), 9);
    let conditions = array_at(&report, "conditions");
    assert_eq!(conditions.len(), 8);
    let coverage =
        conditions.iter().find(|c| str_at(c, "scope") == "new" && str_at(c, "name") == "coverage").unwrap();
    assert_eq!(str_at(coverage, "kind"), "minimum");
    assert_eq!(at(coverage, "actual").to_json(), "33.33");
    assert_eq!(at(coverage, "limit").to_json(), "80.00");
    let warnings =
        conditions.iter().find(|c| str_at(c, "scope") == "new" && str_at(c, "name") == "warnings").unwrap();
    let offenders = array_at(warnings, "offenders");
    assert_eq!(offenders.len(), 1, "{offenders:?}");
    assert!(offenders[0].as_str().unwrap().starts_with("main.go:15 warning tx0/go:self-assignment: "));
    assert!(!str_at(warnings, "detail").is_empty());
}

#[test]
fn without_a_revision_only_the_whole_tree_is_judged() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    repository(&project, CONFIG);
    project.write("lcov.info", LCOV);
    let run = project.tx0(&["gate"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("note: conditions on new code need --since or --changed"), "{}", run.stdout);
    assert!(run.stdout.contains("  ok    overall errors 0 <= 0"), "{}", run.stdout);
    assert!(run.stdout.ends_with("gate passed: 4 conditions\n"), "{}", run.stdout);
    // A coverage condition without a report fails and says why.
    project.write("lcov.info", "");
    std::fs::remove_file(project.root().join("lcov.info")).unwrap();
    let run = project.tx0(&["gate"]);
    assert_eq!(run.code, Some(2), "a listed report that is missing is an error: {run:?}");
    project.write("tx0.toml", "[gate.overall]\ncoverage = 10\n");
    let run = project.tx0(&["gate", "--format", "agent"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(run.stdout.contains("overall coverage n/a (limit 10%)"), "{}", run.stdout);
}

#[test]
fn without_a_gate_table_any_finding_fails_as_in_check() {
    let project = Project::new();
    project.write("main.go", format!("{BASE}{ADDED}"));
    let run = project.tx0(&["gate"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(run.stdout.contains("FAIL  overall findings 1 > 0"), "{}", run.stdout);
    project.write("tx0.toml", "[gate.new]\ncoverage = 101\nsize = 1\n");
    let run = project.tx0(&["gate"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(
        run.stderr.contains("`coverage` in [gate.new] must be a percentage from 0 to 100"),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("unknown key `size`"), "{}", run.stderr);
}

#[test]
fn agents_get_the_gate_as_a_tool() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    repository(&project, CONFIG);
    project.write("main.go", format!("{BASE}{ADDED}"));
    project.write("lcov.info", LCOV);
    let input = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"gate","arguments":{"changed":true}}}"#;
    let run = project.tx0_with_input(&["mcp"], format!("{input}\n").as_bytes());
    let reply = json(run.stdout.lines().next().unwrap());
    assert_eq!(at(&reply, "result.isError").as_bool(), Some(false));
    assert_eq!(at(&reply, "result.structuredContent.passed").as_bool(), Some(false));
    let text = str_at(&array_at(&reply, "result.content")[0], "text");
    assert!(text.starts_with("tx0 gate: failed: 3 of 8 conditions"), "{text}");
    assert!(text.contains("  warnings: main.go:15 warning tx0/go:self-assignment: "), "{text}");
    assert!(text.contains("note: check_changed counts from the start of its session"), "{text}");

    // The same scope as check_changed with since: HEAD gives the same count.
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"gate","arguments":{"changed":true}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"check_changed","arguments":{"since":"HEAD"}}}"#,
    ]
    .join("\n");
    let run = project.tx0_with_input(&["mcp"], format!("{input}\n").as_bytes());
    let replies: Vec<_> = run.stdout.lines().map(json).collect();
    let conditions = array_at(&replies[0], "result.structuredContent.conditions");
    let new_warnings = conditions
        .iter()
        .find(|c| str_at(c, "scope") == "new" && str_at(c, "name") == "warnings")
        .and_then(|c| c.get("actual"))
        .and_then(tx0_json::Value::as_u64)
        .unwrap();
    let changed = u64_at(&replies[1], "result.structuredContent.summary.blocking")
        + u64_at(&replies[1], "result.structuredContent.summary.hints");
    assert_eq!(new_warnings, changed, "{}", replies[1].to_json());
}
