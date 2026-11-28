//! `tx0 coverage` and the `coverage` tool, run as the built binary.

mod common;

use common::{Project, array_at, have_git, json, str_at, u64_at};

const GO: &str = "package main\n\nfunc F(a int) int {\n\tif a > 0 {\n\t\treturn 1\n\t}\n\treturn 0\n}\n";

fn repository(project: &Project) {
    project.write("src/main.go", GO);
    project.write("tx0.toml", "[coverage]\nreports = [\"lcov.info\"]\n");
    project.git(&["init", "-q"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);
}

#[test]
fn coverage_reports_totals_files_and_new_code() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    repository(&project);
    // Lines 9 and 10 are new; 9 ran, 10 did not.
    project.write("src/main.go", format!("{GO}\nfunc G() int {{\n\treturn 2\n}}\n"));
    project.write(
        "lcov.info",
        "TN:\nSF:/somewhere/else/src/main.go\nDA:3,1\nDA:4,1\nDA:5,0\nDA:7,1\nDA:10,1\nDA:11,0\nend_of_record\nSF:vendor/x.go\nDA:1,1\nend_of_record\n",
    );
    let run = project.tx0(&["coverage", "--changed"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.starts_with("line coverage: 66.66% (4 of 6 lines) in 1 files\n"), "{}", run.stdout);
    assert!(run.stdout.contains("new code since HEAD: 50% (1 of 2 lines)"), "{}", run.stdout);
    assert!(run.stdout.contains("src/main.go: 50% (1 of 2 lines) covered; not run: 11"), "{}", run.stdout);
    assert!(run.stdout.contains("reports: lcov.info (lcov)"), "{}", run.stdout);
    assert!(run.stdout.contains("note: no file of the tree for vendor/x.go"), "{}", run.stdout);

    let report = json(&project.tx0(&["coverage", "--format", "json", "--changed"]).stdout);
    assert_eq!(u64_at(&report, "total.coverable"), 6);
    assert_eq!(str_at(&report, "files.0.path"), "src/main.go");
    assert_eq!(u64_at(&report, "new_code.covered"), 1);
    assert_eq!(u64_at(&report, "new_code.files.0.not_run.0"), 11);
    assert_eq!(str_at(&report, "reports.0.format"), "lcov");
    assert_eq!(array_at(&report, "unmapped").len(), 1);
}

#[test]
fn coverage_needs_a_readable_report() {
    let project = Project::new();
    project.write("a.go", GO);
    let run = project.tx0(&["coverage"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains("no coverage report"), "{}", run.stderr);
    project.write("bad.xml", "<html/>");
    let run = project.tx0(&["coverage", "--coverage", "bad.xml"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains("bad.xml: an XML report with the root element `html`"), "{}", run.stderr);
    let run = project.tx0(&["coverage", "--coverage", "missing.info"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    project.write(
        "cobertura.xml",
        "<coverage><packages><package><classes><class filename=\"a.go\"><lines><line number=\"3\" hits=\"2\"/></lines></class></classes></package></packages></coverage>",
    );
    let run = project.tx0(&["coverage", "--coverage", "cobertura.xml"]);
    assert!(run.stdout.starts_with("line coverage: 100% (1 of 1 lines) in 1 files"), "{run:?}");
}

#[test]
fn agents_get_coverage_as_a_tool() {
    let project = Project::new();
    project.write("a.go", GO);
    project.write("tx0.toml", "");
    project.write("lcov.info", "SF:a.go\nDA:3,1\nDA:5,0\nend_of_record\n");
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"coverage","arguments":{"reports":["lcov.info"]}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"coverage","arguments":{}}}"#,
    ]
    .join("\n")
        + "\n";
    let run = project.tx0_with_input(&["mcp"], input.as_bytes());
    let replies: Vec<_> = run.stdout.lines().map(json).collect();
    assert_eq!(replies.len(), 2, "{run:?}");
    assert_eq!(common::at(&replies[0], "result.isError").as_bool(), Some(false));
    assert_eq!(u64_at(&replies[0], "result.structuredContent.total.covered"), 1);
    assert_eq!(common::at(&replies[1], "result.isError").as_bool(), Some(true));
}
