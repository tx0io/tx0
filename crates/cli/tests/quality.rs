//! `tx0 metrics` and the tools that report metrics, run as the built binary.

mod common;

use common::{Project, array_at, json, str_at, u64_at};

const GO: &str = "package main

// F decides.
func F(a, b int) int {
	if a > 0 && b > 0 {
		for i := 0; i < a; i++ {
			if i == b {
				return i
			}
		}
	}
	return 0
}

func G() {}
";

const PY: &str = "def h(x):\n    return x if x else 0\n";

/// A Go file with a function whose body is long enough to count as duplicated when it
/// occurs twice.
fn go_with_body(package: &str, name: &str, extra: &str) -> String {
    let body = "\tif total > 1 {\n\t\ttotal = total*2 + compute(total, 3)\n\t}\n".repeat(8);
    format!("package {package}\n\n{extra}func {name}(total int) int {{\n{body}\treturn total\n}}\n")
}

#[test]
fn metrics_report_duplicated_code() {
    let project = Project::new();
    project.write("a/a.go", go_with_body("a", "First", ""));
    project.write("b/b.go", go_with_body("b", "Second", "// Second differs only in its name.\n"));
    project.write("c/c.go", GO);
    let run = project.tx0(&["metrics"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("in 1 runs of at least 100 tokens"), "{}", run.stdout);
    assert!(run.stdout.contains("b/b.go:4-30  repeats  a/a.go:3-29"), "{}", run.stdout);
    let report = json(&project.tx0(&["metrics", "--format", "json"]).stdout);
    assert_eq!(u64_at(&report, "duplication.duplicated"), 54);
    assert_eq!(str_at(&report, "duplication.duplicates.0.original.path"), "a/a.go");
    assert_eq!(u64_at(&report, "duplication.duplicates.0.copy.first_line"), 4);
    assert_eq!(array_at(&report, "duplication.files").len(), 2);

    // Without [duplicates], check reports no duplicates; with it, the copy is a finding.
    assert_eq!(project.tx0(&["check"]).code, Some(0));
    project.write("tx0.toml", "[duplicates]\nlevel = \"note\"\n");
    let run = project.tx0(&["check"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(
        run.stdout.contains("note[tx0/core:duplicate-code]: lines 4-30 repeat lines 3-29 in a/a.go"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("--> b/b.go:4:1"), "{}", run.stdout);
    // Limited to a path, the copy of code elsewhere is still found; the original is not a copy.
    assert_eq!(project.tx0(&["check", "a"]).code, Some(0));
    assert_eq!(project.tx0(&["check", "b"]).code, Some(1));
    project.write("tx0.toml", "[duplicates]\nmin_tokens = 500\n");
    assert_eq!(project.tx0(&["check"]).code, Some(0));
    project.write("tx0.toml", "[duplicates]\nexclude = [\"b/**\"]\n");
    assert_eq!(project.tx0(&["check"]).code, Some(0));
    project.write("tx0.toml", "[duplicates]\nmin_tokens = 5\n");
    let run = project.tx0(&["check"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    assert!(run.stderr.contains("`min_tokens` in [duplicates] must be at least 10"), "{}", run.stderr);
}

#[test]
fn metrics_reports_totals_and_ranks_functions() {
    let project = Project::new();
    project.write("src/main.go", GO);
    project.write("lib/h.py", PY);
    project.write("README.md", "not measured\n");
    let run = project.tx0(&["metrics"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.starts_with("2 files, 17 lines, 14 lines of code, 1 comment lines"), "{}", run.stdout);
    assert!(run.stdout.contains("3 functions; complexity 8 in total"), "{}", run.stdout);
    let ranked: Vec<&str> = run.stdout.lines().filter(|l| l.contains(".go:") || l.contains(".py:")).collect();
    assert_eq!(ranked.len(), 3, "{}", run.stdout);
    assert!(ranked[0].ends_with("src/main.go:4 F"), "{ranked:?}");
    assert!(ranked[0].trim_start().starts_with("5        7      10       2"), "{ranked:?}");
    assert!(run.stdout.ends_with("2 files measured, 0 from the cache\n"), "{}", run.stdout);

    let again = project.tx0(&["metrics", "--top", "1", "--sort", "length"]);
    assert!(again.stdout.ends_with("2 files measured, 2 from the cache\n"), "{}", again.stdout);
    assert_eq!(again.stdout.matches("src/main.go:4 F").count(), 1);
    assert!(!again.stdout.contains("lib/h.py:1"));
}

#[test]
fn metrics_in_json_list_every_file_and_function() {
    let project = Project::new();
    project.write("src/main.go", GO);
    project.write("lib/h.py", PY);
    project.write("tx0.toml", "");
    let run = project.tx0(&["metrics", "--format", "json", "src"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    let report = json(&run.stdout);
    assert_eq!(u64_at(&report, "totals.files"), 1);
    assert_eq!(u64_at(&report, "totals.max_complexity"), 5);
    let files = array_at(&report, "files");
    assert_eq!(files.len(), 1);
    assert_eq!(str_at(&files[0], "path"), "src/main.go");
    assert_eq!(str_at(&files[0], "language"), "go");
    assert_eq!(str_at(&files[0], "functions.0.name"), "F");
    assert_eq!(u64_at(&files[0], "functions.0.params"), 2);
    assert_eq!(u64_at(&files[0], "functions.0.nesting"), 7);
    assert_eq!(u64_at(&files[0], "functions.1.end_line"), 15);
}

#[test]
fn a_check_that_reports_duplicates_takes_the_measures_in_the_same_pass() {
    let project = Project::new();
    project.write("src/main.go", GO);
    project.write("lib/h.py", PY);
    project.write("tx0.toml", "[duplicates]\n");
    assert_eq!(project.tx0(&["check"]).code, Some(0));
    let report = json(&project.tx0(&["metrics", "--format", "json"]).stdout);
    assert_eq!(u64_at(&report, "cached"), 2);
}

#[test]
fn a_plain_check_leaves_the_measures_to_the_commands_that_need_them() {
    let project = Project::new();
    project.write("src/main.go", GO);
    project.write("lib/h.py", PY);
    assert_eq!(project.tx0(&["check"]).code, Some(0));
    let first = json(&project.tx0(&["metrics", "--format", "json"]).stdout);
    assert_eq!(u64_at(&first, "cached"), 0);
    assert_eq!(u64_at(&first, "totals.files"), 2);
    let again = json(&project.tx0(&["metrics", "--format", "json"]).stdout);
    assert_eq!(u64_at(&again, "cached"), 2);
}

#[test]
fn excluded_and_generated_files_are_not_measured() {
    let project = Project::new();
    project.write("src/main.go", GO);
    project.write("vendor/v.go", GO);
    project.write("gen/g.go", "// Code generated by hand. DO NOT EDIT.\n\npackage gen\n");
    project.write("tx0.toml", "exclude = [\"vendor/**\"]\n");
    let run = project.tx0(&["metrics"]);
    assert!(
        run.stdout.contains("1 files measured, 0 from the cache, 1 generated files left out"),
        "{}",
        run.stdout
    );
}

#[test]
fn metrics_rejects_unknown_options() {
    let project = Project::new();
    assert_eq!(project.tx0(&["metrics", "--sort", "size"]).code, Some(2));
    assert_eq!(project.tx0(&["metrics", "--format", "sarif"]).code, Some(2));
    assert_eq!(project.tx0(&["metrics", "--nope"]).code, Some(2));
}

#[test]
fn agents_get_metrics_as_a_tool() {
    let project = Project::new();
    project.write("src/main.go", GO);
    project.write("tx0.toml", "");
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"metrics","arguments":{"paths":["src"],"top":1}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"metrics","arguments":{"sort":"size"}}}"#,
    ]
    .join("\n")
        + "\n";
    let run = project.tx0_with_input(&["mcp"], input.as_bytes());
    let replies: Vec<_> = run.stdout.lines().map(json).collect();
    assert_eq!(replies.len(), 3, "{run:?}");
    let result = &replies[1];
    assert_eq!(common::at(result, "result.isError").as_bool(), Some(false));
    assert_eq!(u64_at(result, "result.structuredContent.totals.functions"), 2);
    assert_eq!(array_at(result, "result.structuredContent.top").len(), 1);
    assert_eq!(str_at(result, "result.structuredContent.files.0.path"), "src/main.go");
    assert_eq!(common::at(&replies[2], "result.isError").as_bool(), Some(true));
}
