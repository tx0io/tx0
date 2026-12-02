//! The built `tx0` binary, run as a user runs it: exit codes, output formats, configuration,
//! suppressions, fixes and the cache.

mod common;

use std::collections::BTreeSet;
use std::fs;

use common::{Project, Run, array_at, have_git, json, str_at, u64_at};

const GO_BAD: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n";
const GO_GOOD: &str = "package main\n\nfunc main() {}\n";

/// One file per language pack, each with one finding of the default tier.
const EVERY_LANGUAGE: [(&str, &str, &str); 11] = [
    ("a.go", GO_BAD, "tx0/go:self-assignment"),
    ("a.py", "def f(x):\n    return x or x\n", "tx0/python:identical-operands"),
    ("a.js", "function f(x) {\n  x = x;\n  return x;\n}\n", "tx0/ts:self-assignment"),
    ("a.ts", "function f(x: number): number {\n  x = x;\n  return x;\n}\n", "tx0/ts:self-assignment"),
    ("a.tsx", "function F(x: number) {\n  x = x;\n  return <div>{x}</div>;\n}\n", "tx0/ts:self-assignment"),
    (
        "A.java",
        "class A {\n  boolean f(int x) {\n    return x > 0 && x > 0;\n  }\n}\n",
        "tx0/java:identical-operands",
    ),
    ("a.c", "int f(int x) {\n  return x % 1;\n}\n", "tx0/c:remainder-by-one"),
    ("a.php", "<?php\nfunction f($x)\n{\n    $x = $x;\n    return $x;\n}\n", "tx0/php:self-assignment"),
    ("a.rs", "pub fn f(mut x: i32) -> i32 {\n    x = x;\n    x\n}\n", "tx0/rust:self-assignment"),
    (
        "a.cs",
        "class A\n{\n    int F(int x)\n    {\n        x = x;\n        return x;\n    }\n}\n",
        "tx0/csharp:self-assignment",
    ),
    (
        "a.kt",
        "fun f(y: Int): Int {\n    var x = y\n    x = x\n    return x\n}\n",
        "tx0/kotlin:self-assignment",
    ),
];

#[test]
fn exit_codes_tell_clean_from_findings() {
    let project = Project::new();
    project.write("main.go", GO_GOOD);
    let clean = project.tx0(&["check"]);
    assert_eq!(clean.code, Some(0), "{clean:?}");
    assert_eq!(
        clean.stdout,
        "0 findings in 0 files; 1 file checked, 0 from the cache, 0 findings suppressed\n"
    );

    project.write("main.go", GO_BAD);
    let found = project.tx0(&["check"]);
    assert_eq!(found.code, Some(1), "{found:?}");
    assert!(found.stdout.starts_with("warning[tx0/go:self-assignment]: `x` is assigned to itself\n"));
    assert!(found.stdout.contains(" --> main.go:5:2  "), "{}", found.stdout);
    assert!(found.stderr.is_empty(), "{}", found.stderr);
}

#[test]
fn every_language_pack_reports_through_the_binary() {
    let project = Project::new();
    for (path, text, _) in EVERY_LANGUAGE {
        project.write(path, text);
    }
    let run = project.tx0(&["check", "--format", "json"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    let found: BTreeSet<(String, String)> = run
        .stdout
        .lines()
        .map(|line| {
            let finding = json(line);
            (str_at(&finding, "path").to_owned(), str_at(&finding, "rule").to_owned())
        })
        .collect();
    let wanted: BTreeSet<(String, String)> =
        EVERY_LANGUAGE.iter().map(|(path, _, rule)| ((*path).to_owned(), (*rule).to_owned())).collect();
    assert_eq!(found, wanted);
}

#[test]
fn json_lines_have_a_stable_shape() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    let run = project.tx0(&["check", "--format", "json"]);
    assert_eq!(run.code, Some(1));
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(lines.len(), 1, "no summary line in JSON output: {}", run.stdout);
    let finding = json(lines[0]);
    assert_eq!(str_at(&finding, "rule"), "tx0/go:self-assignment");
    assert_eq!(str_at(&finding, "severity"), "warning");
    assert_eq!(str_at(&finding, "path"), "main.go");
    assert_eq!(str_at(&finding, "message"), "`x` is assigned to itself");
    let identity = str_at(&finding, "identity");
    assert!(identity.len() == 64 && identity.bytes().all(|b| b.is_ascii_hexdigit()), "{identity}");
    let start = u64_at(&finding, "range.start_offset");
    let end = u64_at(&finding, "range.end_offset");
    assert_eq!(&GO_BAD[usize::try_from(start).unwrap()..usize::try_from(end).unwrap()], "x");
    assert_eq!((u64_at(&finding, "range.start_line"), u64_at(&finding, "range.start_column")), (5, 2));
    assert!(array_at(&finding, "labels").is_empty());
    assert_eq!(array_at(&finding, "notes").len(), 1);
    assert_eq!(str_at(&finding, "fix.applicability"), "safe");
    assert_eq!(str_at(&finding, "fix.description"), "remove the assignment");
}

#[test]
fn sarif_is_one_valid_document() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    project.write("lib/b.py", "def f(x):\n    return x or x\n");
    let run = project.tx0(&["check", "--format", "sarif"]);
    assert_eq!(run.code, Some(1), "{run:?}");
    let sarif = json(&run.stdout);
    assert_eq!(str_at(&sarif, "version"), "2.1.0");
    assert_eq!(str_at(&sarif, "runs.0.tool.driver.name"), "tx0");
    assert_eq!(str_at(&sarif, "runs.0.columnKind"), "utf16CodeUnits");
    let rules: Vec<&str> =
        array_at(&sarif, "runs.0.tool.driver.rules").iter().map(|r| str_at(r, "id")).collect();
    assert_eq!(rules, ["tx0/go:self-assignment", "tx0/python:identical-operands"]);
    let results = array_at(&sarif, "runs.0.results");
    assert_eq!(results.len(), 2);
    let uris: Vec<&str> =
        results.iter().map(|r| str_at(r, "locations.0.physicalLocation.artifactLocation.uri")).collect();
    assert_eq!(uris, ["lib/b.py", "main.go"]);
    for result in results {
        assert_eq!(str_at(result, "level"), "warning");
        assert!(u64_at(result, "locations.0.physicalLocation.region.startLine") > 0);
        assert_eq!(str_at(result, "partialFingerprints.tx0/v1").len(), 64);
    }
}

#[test]
fn usage_errors_exit_with_two() {
    let project = Project::new();
    for args in [
        &["frobnicate"][..],
        &["check", "--format", "xml"],
        &["check", "--format"],
        &["check", "--since"],
        &["check", "--bogus"],
        &["check", "--max-findings", "x"],
        &["check", "--level", "fatal"],
        &["check", "--changed", "--since", "HEAD"],
        &["suppress", "abcd1234"],
        &["explain"],
        &["fix", "--safe"],
        &["rules", "--path"],
        &["tree", "--depth", "x"],
        &["diff", "only-one"],
        &["--bogus"],
    ] {
        let run = project.tx0(args);
        assert_eq!(run.code, Some(2), "{args:?}: {run:?}");
        assert!(
            run.stderr.starts_with("tx0: ")
                && run.stderr.ends_with("see `tx0 --help`, or `tx0 COMMAND --help` for one command\n"),
            "{args:?}: {}",
            run.stderr
        );
        assert_eq!(
            run.stderr.lines().count(),
            2,
            "one line and a pointer to the help, not the help: {}",
            run.stderr
        );
        assert!(run.stdout.is_empty(), "{args:?}: {}", run.stdout);
    }
    let typo = project.tx0(&["check", "--max-finding", "3"]);
    assert!(
        typo.stderr.starts_with("tx0: unknown option `--max-finding`; did you mean `--max-findings`?\n"),
        "{}",
        typo.stderr
    );
    // Only options the command takes are suggested; one another command takes is named so.
    let other = project.tx0(&["explain", "tx0/go:self-assignment", "--tier", "all"]);
    assert!(
        other.stderr.starts_with(
            "tx0: unknown option `--tier`; `tx0 explain` does not take it, see `tx0 explain --help`\n"
        ),
        "{}",
        other.stderr
    );
    let near = project.tx0(&["fix", "--dry-runn"]);
    assert!(
        near.stderr.starts_with("tx0: unknown option `--dry-runn`; did you mean `--dry-run`?\n"),
        "{}",
        near.stderr
    );
}

/// `fix` takes --tier, --profile and --use as check does, to apply the fixes of rules the
/// configuration does not run.
#[test]
fn fix_takes_the_tier_of_check() {
    let project = Project::new();
    let go =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    // The fix is unsafe, as every fix of a rule outside tier default.
    let default = project.tx0(&["fix", "p.go", "--dry-run", "--unsafe"]);
    assert_eq!(default.stdout, "0 fixes would be applied in 0 files\n", "{default:?}");
    let all = project.tx0(&["fix", "p.go", "--tier", "all", "--unsafe"]);
    assert_eq!(all.code, Some(0), "{all:?}");
    assert!(!project.read("p.go").contains("break"), "{all:?}");
}

#[test]
fn help_and_version() {
    let project = Project::new();
    for args in [&[][..], &["help"], &["--help"], &["-h"]] {
        let run = project.tx0(args);
        assert_eq!(run.code, Some(0));
        assert!(run.stdout.starts_with("usage: tx0 <command> [options]\n"), "{args:?}");
    }
    let version = project.tx0(&["--version"]);
    assert_eq!(version.code, Some(0));
    assert_eq!(version.stdout, format!("tx0 {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn failures_of_the_system_exit_with_three_and_say_why() {
    let project = Project::new();
    let missing = project.outside("missing");
    let run = project.tx0(&["check", missing.to_str().unwrap()]);
    assert_eq!(run.code, Some(3));
    assert!(run.stdout.is_empty());
    assert!(run.stderr.starts_with(&format!("tx0: {}: ", missing.display())), "{}", run.stderr);
}

#[test]
fn timings_go_to_standard_error() {
    let project = Project::new();
    project.write("main.go", GO_GOOD);
    let run = project.tx0(&["check", "--timings"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    for step in ["load index: ", "refresh: ", "check: "] {
        assert!(run.stderr.contains(step), "{step}: {}", run.stderr);
    }
    assert!(!run.stdout.contains(" ms\n"), "{}", run.stdout);
}

#[test]
fn configuration_chooses_tier_levels_and_overrides() {
    let project = Project::new();
    let redundant_break =
        "package p\n\nfunc f(x int) int {\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\treturn x\n}\n";
    project.write("p.go", redundant_break);
    project.write("gen/g.go", GO_BAD);
    project.write("main.go", GO_BAD);

    let rules = |run: &common::Run| -> Vec<(String, String, String)> {
        run.stdout
            .lines()
            .map(|line| {
                let f = json(line);
                (str_at(&f, "path").into(), str_at(&f, "rule").into(), str_at(&f, "severity").into())
            })
            .collect()
    };
    let default = project.tx0(&["check", "--format", "json"]);
    assert_eq!(rules(&default).len(), 2, "redundant-break is not in the default tier");

    project.write("tx0.toml", common::ALL_TIER);
    let all = project.tx0(&["check", "--format", "json"]);
    assert!(rules(&all).contains(&("p.go".into(), "tx0/go:redundant-break".into(), "warning".into())));

    project.write(
        "tx0.toml",
        "[rules]\n\"tx0/go:self-assignment\" = \"error\"\n\n[[overrides]]\npaths = [\"gen/**\"]\nrules = { \"tx0/go:self-assignment\" = \"off\" }\n",
    );
    let overridden = project.tx0(&["check", "--format", "json"]);
    assert_eq!(rules(&overridden), [("main.go".into(), "tx0/go:self-assignment".into(), "error".into())]);

    project.write("tx0.toml", "exclude = [\"main.go\", \"gen/**\"]\n");
    assert_eq!(project.tx0(&["check"]).code, Some(0));

    project.write("tx0.toml", "[rules]\n\"tx0/go:*\" = \"off\"\n");
    let off = project.tx0(&["check"]);
    assert_eq!(off.code, Some(0), "{off:?}");
}

#[test]
fn invalid_configuration_names_its_lines() {
    let project = Project::new();
    project.write("main.go", GO_GOOD);
    project.write("tx0.toml", "# tx0\n\ntier = \"bogus\"\n");
    let run = project.tx0(&["check"]);
    assert_eq!(run.code, Some(2), "{run:?}");
    let config = project.root().join("tx0.toml");
    assert!(run.stderr.starts_with(&format!("{}: unknown tier `bogus`", config.display())), "{}", run.stderr);
    assert!(run.stderr.contains("at line 3, column 8"), "{}", run.stderr);
    assert!(run.stdout.is_empty());

    project.write("tx0.toml", "tier = \n");
    let syntax = project.tx0(&["check"]);
    assert_eq!(syntax.code, Some(2));
    assert!(syntax.stderr.contains("at line 1"), "{}", syntax.stderr);

    project.write(
        "tx0.toml",
        "[rules]\n\"tx0/go:self-asignment\" = \"off\"\n\"tx0/go:nothing-like-this\" = \"off\"\n",
    );
    let unknown = project.tx0(&["check"]);
    assert_eq!(unknown.code, Some(2));
    assert_eq!(unknown.stderr.lines().count(), 2, "one line per problem: {}", unknown.stderr);
    assert!(unknown.stderr.contains("tx0/go:self-assignment"), "a suggestion: {}", unknown.stderr);

    for command in [&["rules"][..], &["explain", "tx0/go:self-assignment", "main.go"], &["fix"]] {
        assert_eq!(project.tx0(command).code, Some(2), "{command:?}");
    }
}

#[test]
fn suppressions_need_reasons_and_expire() {
    let project = Project::new();
    let with = |comment: &str| GO_BAD.replace("\tx = x\n", &format!("\tx = x // {comment}\n"));

    project.write("main.go", with("tx0: ignore[tx0/go:self-assignment] reason=\"demo\" until=2999-12-31"));
    let active = project.tx0(&["check"]);
    assert_eq!(active.code, Some(0), "{active:?}");
    assert!(active.stdout.ends_with("1 finding suppressed\n"), "{}", active.stdout);

    project.write("main.go", with("tx0: ignore[tx0/go:*] reason=\"demo\""));
    assert_eq!(project.tx0(&["check"]).code, Some(0));

    project.write("main.go", with("tx0: ignore[tx0/go:self-assignment] reason=\"demo\" until=2020-01-01"));
    let expired = project.tx0(&["check", "--format", "json"]);
    assert_eq!(expired.code, Some(1));
    let messages: Vec<String> =
        expired.stdout.lines().map(|l| str_at(&json(l), "message").to_owned()).collect();
    assert_eq!(messages, ["`x` is assigned to itself", "this suppression expired on 2020-01-01"]);

    for (comment, problem) in [
        ("tx0: ignore[tx0/go:self-assignment]", "this suppression gives no reason"),
        ("tx0: ignore[tx0/go:nan-comparison] reason=\"wrong rule\"", "this suppression matches no finding"),
        ("tx0: ignore[tx0/go:no-such-rule] reason=\"unknown rule\"", "this suppression matches no finding"),
        ("tx0: ignore[self-assignment] reason=\"x\"", "this suppression cannot be read"),
    ] {
        project.write("main.go", with(comment));
        let run = project.tx0(&["check", "--format", "json"]);
        assert_eq!(run.code, Some(1), "{comment}");
        let problems: Vec<String> = run
            .stdout
            .lines()
            .map(json)
            .filter(|f| str_at(f, "rule") == "tx0/core:suppression")
            .map(|f| str_at(&f, "message").to_owned())
            .collect();
        assert_eq!(problems.len(), 1, "{comment}: {}", run.stdout);
        assert!(problems[0].starts_with(problem), "{comment}: {problems:?}");
    }

    // A rule that does not run in this check, here one of the tier strict, could not have
    // found anything: its suppression is not reported as matching no finding. With the
    // tier that runs it, it is.
    for comment in [
        "tx0: ignore[tx0/go:unreachable-code] reason=\"not run\"",
        "tx0: ignore[tx0/go:unreachable-code, tx0/go:redundant-break] reason=\"not run\"",
    ] {
        project.write("main.go", with(comment));
        let quiet = project.tx0(&["check", "--format", "json"]);
        assert!(!quiet.stdout.contains("tx0/core:suppression"), "{comment}: {}", quiet.stdout);
        let strict = project.tx0(&["check", "--format", "json", "--tier", "strict"]);
        assert!(
            strict.stdout.contains("this suppression matches no finding"),
            "{comment}: {}",
            strict.stdout
        );
    }
    // One rule that runs is enough for a list to be reported.
    project
        .write("main.go", with("tx0: ignore[tx0/go:unreachable-code, tx0/go:nan-comparison] reason=\"x\""));
    let mixed = project.tx0(&["check", "--format", "json"]);
    assert!(mixed.stdout.contains("this suppression matches no finding"), "{}", mixed.stdout);
    // A path the configuration leaves out of a rule is like a rule that does not run.
    project.write(
        "tx0.toml",
        "[[overrides]]\npaths = [\"main.go\"]\nrules = { \"tx0/go:nan-comparison\" = \"off\" }\n",
    );
    project.write("main.go", with("tx0: ignore[tx0/go:nan-comparison] reason=\"off here\""));
    let off = project.tx0(&["check", "--format", "json"]);
    assert!(!off.stdout.contains("tx0/core:suppression"), "{}", off.stdout);
    std::fs::remove_file(project.root().join("tx0.toml")).unwrap();
}

/// The format changes how findings are shown, not which: `--changed` in the agent and the
/// JSON format reports the same findings and the same gate, and the security hints of the
/// hook come only with `--hints`. Every JSON line says what it is.
#[test]
fn every_format_of_changed_reports_the_same_findings() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_GOOD);
    project.write("app.py", "x = 1\n");
    project.git(&["init", "-q"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);
    project.write("main.go", GO_BAD);
    // A command built from a request: a security rule of the tier recommended, a hint.
    project.write(
        "app.py",
        "import subprocess\nfrom flask import request\n\ndef run():\n    subprocess.call(request.args[\"cmd\"], shell=True)\n",
    );
    let agent = project.tx0(&["check", "--changed", "--format", "agent", "--max-findings", "0"]);
    let json = project.tx0(&["check", "--changed", "--format", "json", "--max-findings", "0"]);
    let lines: Vec<tx0_json::Value> = json.stdout.lines().map(json_line).collect();
    let findings =
        lines.iter().filter(|l| l.get("type").and_then(tx0_json::Value::as_str) == Some("finding")).count();
    assert!(lines.iter().all(|l| l.get("type").is_some()), "{}", json.stdout);
    assert!(
        agent.stdout.starts_with(&format!("tx0: {findings} finding")),
        "{}\n{}",
        agent.stdout,
        json.stdout
    );
    assert_eq!(agent.code, json.code, "the same gate");
    let hints = project.tx0(&["check", "--changed", "--hints", "--format", "json", "--max-findings", "0"]);
    assert!(hints.stdout.lines().count() >= findings, "{}", hints.stdout);
}

fn json_line(line: &str) -> tx0_json::Value {
    tx0_json::parse(line).unwrap_or_else(|e| panic!("{e:?}: {line}"))
}

#[test]
fn since_reports_only_changed_lines_and_untracked_files() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_BAD);
    project.write("old.go", "package main\n\nfunc g(a bool) bool { return a && a }\n");
    project.write(".gitignore", "ignored.go\n");
    project.git(&["init", "-q"]);
    project.git(&["config", "user.name", "Test"]);
    project.git(&["config", "user.email", "test@example.com"]);
    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "first"]);

    project.write("main.go", GO_BAD.replace("\t_ = x\n", "\t_ = x\n\ty := 2\n\ty = y\n\t_ = y\n"));
    project.write("new.go", "package main\n\nfunc h(b bool) bool { return b || b }\n");
    project.write("ignored.go", "package main\n\nfunc i(b bool) bool { return b || b }\n");

    let all = project.tx0(&["check", "--format", "json"]);
    assert_eq!(all.stdout.lines().count(), 4, "ignored.go is not checked: {}", all.stdout);
    let since = project.tx0(&["check", "--format", "json", "--since", "HEAD"]);
    assert_eq!(since.code, Some(1), "{since:?}");
    let found: Vec<(String, u64)> = since
        .stdout
        .lines()
        .map(json)
        .map(|f| (str_at(&f, "path").to_owned(), u64_at(&f, "range.start_line")))
        .collect();
    assert_eq!(found, [("main.go".to_owned(), 8), ("new.go".to_owned(), 3)]);

    // Only the changed files are checked: main.go and new.go, not old.go.
    let human = project.tx0(&["check", "--since", "HEAD"]);
    assert!(
        human
            .stdout
            .ends_with("2 findings in 2 files; 2 files checked, 2 from the cache, 0 findings suppressed\n"),
        "{}",
        human.stdout
    );

    project.git(&["add", "."]);
    project.git(&["commit", "-q", "-m", "second"]);
    assert_eq!(project.tx0(&["check", "--since", "HEAD"]).code, Some(0));

    let bad = project.tx0(&["check", "--since", "no-such-revision"]);
    assert_eq!(bad.code, Some(2), "{bad:?}");
    assert!(bad.stderr.starts_with("tx0: --since no-such-revision: git diff"), "{}", bad.stderr);
}

#[test]
fn since_outside_a_repository_is_a_usage_error() {
    if !have_git() {
        return;
    }
    let project = Project::new();
    project.write("main.go", GO_GOOD);
    // Keep git from finding a repository above the temporary directory.
    let run = project
        .command()
        .args(["check", "--since", "HEAD"])
        .env("GIT_CEILING_DIRECTORIES", project.outside(""))
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(2), "{run:?}");
}

#[test]
fn fix_rewrites_files_and_is_idempotent() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    let go = "package p\n\nfunc f(x int, ok bool) int {\n\tx = x\n\tswitch x {\n\tcase 1:\n\t\tx++\n\t\tbreak\n\t}\n\tif ok == true {\n\t\treturn 1\n\t}\n\treturn x\n}\n";
    project.write("p.go", go);
    project.write("a.c", "long f(void) {\n  return 10l;\n}\n");
    project.write("a.js", "var a = 1;\nf(a);\n");

    let safe = project.tx0(&["fix"]);
    assert_eq!(safe.code, Some(0), "{safe:?}");
    // Only rules of tier default have safe fixes: `go:self-assignment` here.
    assert_eq!(safe.stdout, "fixed 1 in p.go\n1 fix applied in 1 file\n");
    assert_eq!(project.read("p.go"), go.replace("\tx = x\n", ""));
    assert_eq!(project.read("a.c"), "long f(void) {\n  return 10l;\n}\n", "unsafe fixes wait for --unsafe");
    assert_eq!(project.read("a.js"), "var a = 1;\nf(a);\n", "unsafe fixes wait for --unsafe");

    let again = project.tx0(&["fix"]);
    assert_eq!(again.stdout, "0 fixes applied in 0 files\n");

    let unsafe_too = project.tx0(&["fix", "--unsafe"]);
    assert_eq!(unsafe_too.code, Some(0), "{unsafe_too:?}");
    assert_eq!(project.read("a.js"), "const a = 1;\nf(a);\n");
    assert_eq!(project.read("a.c"), "long f(void) {\n  return 10L;\n}\n");
    assert!(project.read("p.go").contains("\tif ok {\n"), "{}", project.read("p.go"));
    assert!(!project.read("p.go").contains("break"), "{}", project.read("p.go"));
    assert_eq!(project.tx0(&["fix", "--unsafe"]).stdout, "0 fixes applied in 0 files\n");
    assert_eq!(project.tx0(&["check"]).code, Some(0), "nothing left to find");
}

#[test]
fn rules_lists_every_pack_and_what_runs_on_a_path() {
    let project = Project::new();
    let run = project.tx0(&["rules"]);
    assert_eq!(run.code, Some(0));
    let ids: Vec<&str> = run.stdout.lines().map(|l| l.split_whitespace().next().unwrap()).collect();
    for pack in [
        "tx0/go:",
        "tx0/python:",
        "tx0/ts:",
        "tx0/java:",
        "tx0/c:",
        "tx0/php:",
        "tx0/rust:",
        "tx0/csharp:",
        "tx0/kotlin:",
        "tx0/secrets:",
    ] {
        assert!(ids.iter().any(|id| id.starts_with(pack)), "{pack}");
    }
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ids.len(), "every rule once");

    project.write("tx0.toml", "[rules]\n\"tx0/go:self-assignment\" = \"off\"\n");
    let only = project.tx0(&["rules", "--path", "main.go"]);
    assert!(
        only.stdout.lines().all(|l| l.contains("  runs ")),
        "with a path, only what runs: {}",
        only.stdout
    );
    assert!(only.stdout.contains("tx0/go:identical-operands "), "{}", only.stdout);
    assert!(only.stdout.len() < 100_000, "{} bytes", only.stdout.len());
    let on_path = project.tx0(&["rules", "--path", "main.go", "--all"]);
    assert_eq!(on_path.code, Some(0));
    let line =
        |id: &str| on_path.stdout.lines().find(|l| l.starts_with(&format!("{id} "))).unwrap().to_owned();
    assert!(line("tx0/go:self-assignment").contains("  off "), "{}", line("tx0/go:self-assignment"));
    assert!(line("tx0/go:identical-operands").contains("  runs "));
    assert!(line("tx0/go:redundant-break").contains("  off "), "not in the default tier");
    assert!(line("tx0/python:identical-operands").contains("  off "), "a Python rule does not run on Go");

    let python = project.tx0(&["rules", "--path", "lib/a.py"]);
    let runs: Vec<&str> = python
        .stdout
        .lines()
        .filter(|l| l.contains("  runs "))
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert!(runs.iter().any(|id| id.starts_with("tx0/python:")), "{runs:?}");
    assert!(
        runs.iter().all(|id| id.starts_with("tx0/python:") || id.starts_with("tx0/secrets:")),
        "{runs:?}"
    );
    // Only the rules that look at every text file run on a file of no language.
    let other = project.tx0(&["rules", "--path", "README.md"]);
    let runs: Vec<&str> = other
        .stdout
        .lines()
        .filter(|l| l.contains("  runs "))
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert!(!runs.is_empty() && runs.iter().all(|id| id.starts_with("tx0/secrets:")), "{runs:?}");
    let image = project.tx0(&["rules", "--path", "logo.png"]);
    assert!(image.stdout.is_empty(), "no rule runs on an image: {}", image.stdout);
}

#[test]
fn explain_names_the_deciding_lines() {
    let project = Project::new();
    project.write(
        "tx0.toml",
        "tier = \"recommended\"\n\n[rules]\n\"tx0/go:self-assignment\" = \"error\"\n\n[[overrides]]\npaths = [\"gen/**\"]\nrules = { \"tx0/go:self-assignment\" = \"off\" }\n",
    );
    let run = project.tx0(&["explain", "tx0/go:self-assignment", "gen/a.go"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_eq!(
        run.stdout,
        "tx0/go:self-assignment on gen/a.go: off\n  the rule is in tier `default`, the project uses `recommended` (at line 1 of tx0.toml)\n  `tx0/go:self-assignment` in [rules] (line 4)\n  `tx0/go:self-assignment` in the override at line 6 (line 8)\n"
    );
    let other = project.tx0(&["explain", "tx0/go:self-assignment", "a.go", project.root().to_str().unwrap()]);
    assert!(other.stdout.starts_with("tx0/go:self-assignment on a.go: error\n"), "{}", other.stdout);

    let unknown = project.tx0(&["explain", "tx0/go:nope", "a.go"]);
    assert_eq!(unknown.code, Some(2));
    assert!(unknown.stderr.starts_with("tx0: no rule `tx0/go:nope` is installed\n"), "{}", unknown.stderr);
}

#[test]
fn status_tree_and_diff_report_the_index() {
    let project = Project::new();
    project.write("src/a.go", "package a\n");
    let first = project.tx0(&["status"]);
    assert_eq!(first.code, Some(0));
    assert_eq!(first.stdout, "A src/a.go\n1 file, 1 added, 0 modified, 0 removed, 1 read\n");
    assert_eq!(project.tx0(&["status"]).stdout, "1 file, 0 added, 0 modified, 0 removed, 0 read\n");
    project.write("src/a.go", "package a // changed\n");
    assert!(project.tx0(&["status"]).stdout.starts_with("M src/a.go\n"));

    let tree = project.tx0(&["tree", "--depth", "1"]);
    let lines: Vec<&str> = tree.stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{}", tree.stdout);
    assert!(lines[0].ends_with("  .") && lines[1].ends_with("  src/"));
    assert_eq!(lines[0].split_whitespace().next().unwrap().len(), 64);

    let other = project.outside("other");
    fs::create_dir_all(other.join("src")).unwrap();
    fs::write(other.join("src/a.go"), "package a // changed\n").unwrap();
    fs::write(other.join("b.go"), "package b\n").unwrap();
    let diff = project.tx0(&["diff", ".", other.to_str().unwrap()]);
    assert_eq!(diff.code, Some(0), "{diff:?}");
    assert_eq!(diff.stdout, "b.go\n");
}

#[cfg(unix)]
#[test]
fn files_that_are_not_utf8_are_noted_not_checked() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let project = Project::new();
    project.write("bad.go", b"package main\n\nvar s = \"\xff\xfe\"\n");
    project.write("main.go", GO_GOOD);
    let run = project.tx0(&["check"]);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("note: bad.go is not valid UTF-8 and was not checked\n"), "{}", run.stdout);

    // The file systems of macOS refuse names that are not UTF-8.
    if cfg!(target_os = "macos") {
        return;
    }
    fs::write(project.root().join(OsStr::from_bytes(b"name-\xff.go")), "package main\n").unwrap();
    let status = project.tx0(&["status"]);
    assert_eq!(status.code, Some(0));
    assert!(status.stdout.contains("(name is not valid UTF-8, not indexed)\n"), "{}", status.stdout);
    assert_eq!(project.tx0(&["check"]).code, Some(0));
}

#[test]
fn syntax_errors_are_noted_and_other_findings_kept() {
    let project = Project::new();
    project.write("broken.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n\tif {\n}\n");
    let run = project.tx0(&["check"]);
    assert!(run.code == Some(0) || run.code == Some(1), "{run:?}");
    assert!(
        run.stdout.contains("note: broken.go has syntax errors; its findings may be incomplete\n"),
        "{}",
        run.stdout
    );
}

#[test]
fn a_second_run_reads_from_the_cache() {
    let project = Project::new();
    for (path, text, _) in EVERY_LANGUAGE {
        project.write(path, text);
    }
    let first = project.tx0(&["check"]);
    assert!(
        first.stdout.ends_with(
            "11 findings in 11 files; 11 files checked, 0 from the cache, 0 findings suppressed\n"
        ),
        "{}",
        first.stdout
    );
    let second = project.tx0(&["check"]);
    assert!(
        second.stdout.ends_with("11 files checked, 11 from the cache, 0 findings suppressed\n"),
        "{}",
        second.stdout
    );
    assert_eq!(first.stdout, second.stdout.replace("11 from the cache", "0 from the cache"));

    project.write("a.go", GO_GOOD);
    let third = project.tx0(&["check"]);
    assert!(
        third.stdout.ends_with(
            "10 findings in 10 files; 11 files checked, 10 from the cache, 0 findings suppressed\n"
        ),
        "{}",
        third.stdout
    );
}

#[test]
fn a_cache_another_process_writes_is_used() {
    let project = Project::new();
    project.write("main.go", GO_BAD);
    assert_eq!(project.tx0(&["check"]).code, Some(1));
    let store =
        tx0_store::SegmentStore::open(&project.cache().join("store"), tx0_store::Config::default()).unwrap();
    store.put(b"written by another process").unwrap();
    for _ in 0..2 {
        let run = project.tx0(&["check"]);
        assert_eq!(run.code, Some(1), "{run:?}");
        assert!(run.stdout.contains("1 file checked, 1 from the cache"), "{}", run.stdout);
    }
    drop(store);
    let fresh = project.tx0(&["check", "--no-cache"]);
    assert!(fresh.stdout.contains("1 file checked, 0 from the cache"), "{}", fresh.stdout);
}

#[cfg(unix)]
#[test]
fn a_cache_that_cannot_be_written_is_read() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new();
    project.write("main.go", GO_BAD);
    assert_eq!(project.tx0(&["check"]).code, Some(1));
    let read_only = |mode| {
        for dir in [project.cache(), project.cache().join("store"), project.cache().join("store/segments")] {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    read_only(0o555);
    project.write("other.go", GO_BAD);
    let run = project.tx0(&["check"]);
    read_only(0o755);
    assert_eq!(run.code, Some(1), "{run:?}");
    assert!(run.stdout.contains("2 files checked, 1 from the cache"), "{}", run.stdout);
}

#[test]
fn the_cache_falls_back_to_xdg_and_home() {
    let project = Project::new();
    project.write("main.go", GO_GOOD);
    let run = project.command().arg("check").env_remove("TX0_CACHE").output().unwrap();
    assert_eq!(run.status.code(), Some(0));
    assert!(project.outside("xdg/tx0/store").is_dir());

    let run = project
        .command()
        .arg("status")
        .env_remove("TX0_CACHE")
        .env_remove("XDG_CACHE_HOME")
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(0));
    let home_cache = if cfg!(target_os = "macos") { "home/Library/Caches/tx0" } else { "home/.cache/tx0" };
    assert!(project.outside(home_cache).join("roots").is_dir());
    assert!(!project.cache().exists(), "nothing went to TX0_CACHE");
}

#[test]
fn init_writes_a_configuration_that_check_accepts() {
    let project = Project::new();
    let run = project.tx0(&["init"]);
    assert_eq!(run.code, Some(0));
    assert!(run.stdout.starts_with("wrote "), "{}", run.stdout);
    assert!(run.stdout.contains("tx0 mcp"));
    assert!(project.tx0(&["init"]).stdout.contains("exists; nothing written"));
    assert_eq!(project.tx0(&["check"]).code, Some(0));
    // The written file sets no tier, so a profile still chooses its own: --profile ci finds
    // what it finds without tx0.toml.
    project
        .write("p.go", "package p\n\nfunc f(x int) int {\n\tif x == x {\n\t\treturn 1\n\t}\n\treturn 0\n}\n");
    let with = project.tx0(&["check", "--profile", "ci", "--format", "json"]).stdout;
    let config = project.read("tx0.toml");
    std::fs::remove_file(project.root().join("tx0.toml")).unwrap();
    let without = project.tx0(&["check", "--profile", "ci", "--format", "json"]).stdout;
    project.write("tx0.toml", &config);
    assert_eq!(with.lines().count(), without.lines().count(), "with:\n{with}\nwithout:\n{without}");
    assert!(!config.lines().any(|l| l.trim_start().starts_with("tier")), "{config}");
}

#[cfg(target_os = "linux")]
#[test]
fn watch_shows_changes_as_they_happen() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Duration;

    let project = Project::new();
    project.write("src/a.go", "package a\n");
    let mut child = project.command().arg("watch").stdout(Stdio::piped()).spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if send.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let next = || lines.recv_timeout(Duration::from_secs(10)).expect("a line from watch");
    let first = next();
    assert_eq!(first, "watching 1 file in 2 directories");
    // The watches are in place once the first line is printed.
    project.write("src/b.go", "package a\n");
    let mut seen = Vec::new();
    loop {
        let line = next();
        if line.starts_with("  index updated in ") {
            break;
        }
        seen.push(line);
    }
    child.kill().unwrap();
    let _ = child.wait();
    assert_eq!(seen, ["A src/b.go"]);
}

/// Under nohup or a service manager standard input is closed or at its end: watching goes
/// on until a signal ends it.
#[cfg(target_os = "linux")]
#[test]
fn watch_goes_on_without_input_until_a_signal() {
    use std::io::{BufRead, BufReader};
    use std::os::unix::process::ExitStatusExt;
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Duration;

    let project = Project::new();
    project.write("src/a.go", "package a\n");
    let mut child =
        project.command().arg("watch").stdin(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if send.send(line.unwrap()).is_err() {
                break;
            }
        }
    });
    let next = || lines.recv_timeout(Duration::from_secs(10)).expect("a line from watch");
    assert!(next().starts_with("watching "));
    for name in ["b", "c"] {
        std::thread::sleep(Duration::from_millis(300));
        assert!(child.try_wait().unwrap().is_none(), "watch ended without a signal");
        project.write(&format!("src/{name}.go"), "package a\n");
        while !next().starts_with("  index updated in ") {}
    }
    let pid = child.id().to_string();
    assert!(std::process::Command::new("kill").args(["-TERM", &pid]).status().unwrap().success());
    let status = child.wait().unwrap();
    assert_eq!(status.signal(), Some(15), "{status:?}");
}

/// The id of the one finding of `rule` in a JSON run.
fn id_of(run: &common::Run, rule: &str) -> String {
    let line =
        run.stdout.lines().map(json).find(|f| str_at(f, "rule") == rule).expect("a finding of the rule");
    str_at(&line, "id").to_owned()
}

/// A problem with a suppression comment is explained as such and cannot itself be
/// suppressed; a suppression on a CRLF file keeps its line endings; dates must be dates.
#[test]
fn suppressing_and_explaining_problems_of_suppressions_and_crlf_files() {
    let project = Project::new();
    project.write("main.go", GO_BAD.replace("\tx = x\n", "\tx = x // tx0: ignore[tx0/go:self-assignment]\n"));
    let run = project.tx0(&["check", "--format", "json"]);
    let problem = id_of(&run, "tx0/core:suppression");
    let card = project.tx0(&["explain", &problem]);
    assert_eq!(card.code, Some(0), "{card:?}");
    assert!(card.stdout.starts_with(&format!("finding {problem} in main.go\n")), "{}", card.stdout);
    assert!(card.stdout.contains("tx0/core:suppression\nfinds: suppression comments"), "{}", card.stdout);
    assert!(card.stdout.contains("fix: correct or remove the comment"), "{}", card.stdout);
    let refused = project.tx0(&["suppress", &problem, "--reason", "x"]);
    assert_eq!(refused.code, Some(2), "{refused:?}");
    assert!(refused.stderr.contains("is a problem with a suppression comment"), "{}", refused.stderr);

    project.write("main.go", GO_BAD.replace('\n', "\r\n"));
    let id = id_of(&project.tx0(&["check", "--format", "json"]), "tx0/go:self-assignment");
    let bad_date = project.tx0(&["suppress", &id, "--reason", "later", "--until", "next week"]);
    assert_eq!(bad_date.code, Some(2), "{bad_date:?}");
    assert!(
        bad_date.stderr.contains("`next week` is not a date written as YYYY-MM-DD"),
        "{}",
        bad_date.stderr
    );
    let suppressed = project.tx0(&["suppress", &id, "--reason", "kept on purpose", "--until", "2999-01-01"]);
    assert_eq!(suppressed.code, Some(0), "{suppressed:?}");
    let text = project.read("main.go");
    assert!(
        text.contains("tx0: ignore[tx0/go:self-assignment] reason=\"kept on purpose\" until=2999-01-01"),
        "{text}"
    );
    assert!(
        text.split_inclusive('\n').all(|l| l.ends_with("\r\n")),
        "every line still ends with CRLF: {text:?}"
    );
    assert_eq!(project.tx0(&["check"]).code, Some(0), "suppressed");
}

/// `TX0_FILE_BUDGET_LOG` names a file that gets the steps and the most bytes held of every
/// analysed file, and `--timings` gives the largest of both, to calibrate the budgets.
#[test]
fn the_work_of_each_file_can_be_logged() {
    let project = Project::new();
    project.write("a.go", "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\t_ = x\n}\n");
    project.write("b.py", "def f(x):\n    return x + 1\n");
    let log = project.outside("budget.log");
    let run = Run::from(
        project
            .command()
            .args(["check", "--no-cache", "--timings"])
            .env("TX0_FILE_BUDGET_LOG", &log)
            .output()
            .unwrap(),
    );
    assert!(run.stderr.contains("most work in the analysis of one file:"), "{}", run.stderr);
    assert!(run.stderr.contains("most memory held by the analysis of one file:"), "{}", run.stderr);
    let text = std::fs::read_to_string(&log).unwrap();
    let mut paths: Vec<&str> = text
        .lines()
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 3, "{line}");
            assert!(fields[0].parse::<u64>().is_ok() && fields[1].parse::<u64>().is_ok(), "{line}");
            fields[2]
        })
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, ["a.go", "b.py"]);
}

/// Past the budget of the second phase, none of its findings are given, and every format
/// says so once; with any number of threads.
#[test]
fn findings_across_files_past_their_budget_are_left_out_with_a_note() {
    let project = Project::new();
    project.write("tx0.toml", common::ALL_TIER);
    project.write(
        "api/user.go",
        "package api\n\nimport (\n\t\"database/sql\"\n\t\"net/http\"\n\n\t\"example.com/app/store\"\n)\n\nfunc user(db *sql.DB, w http.ResponseWriter, r *http.Request) {\n\tstore.Find(db, r.FormValue(\"name\"))\n}\n",
    );
    project.write(
        "store/find.go",
        "package store\n\nimport \"database/sql\"\n\nfunc Find(db *sql.DB, name string) {\n\tquery := \"SELECT id FROM users WHERE name = '\" + name + \"'\"\n\tdb.Query(query)\n}\n",
    );
    let run = |format: &str, threads: &str, steps: Option<&str>| {
        let mut command = project.command();
        command.args(["check", "--no-cache", "--format", format]).env("TX0_THREADS", threads);
        if let Some(steps) = steps {
            command.env("TX0_SECOND_PHASE_STEPS", steps);
        }
        Run::from(command.output().unwrap())
    };
    let flow = "tx0/go:sql-query-from-request";
    assert!(run("json", "1", None).stdout.contains(flow), "within the budget");
    let note = "the rules across files of Go exceeded their budget of 1 steps for 2 files; none of their \
                findings are reported";
    for format in ["human", "agent", "json", "sarif"] {
        let one = run(format, "1", Some("1"));
        let eight = run(format, "8", Some("1"));
        assert_eq!((&one.stdout, one.code), (&eight.stdout, eight.code), "{format}");
        assert!(!one.stdout.contains(flow), "{format}: {}", one.stdout);
        let both = format!("{}{}", one.stdout, one.stderr);
        assert!(both.contains(note), "{format}: {both}");
    }
    let json = run("json", "1", Some("1")).stdout;
    let line = json.lines().find(|l| l.contains("rules across files")).unwrap();
    assert!(!line.contains("\"path\""), "a note about the project names no file: {line}");
}

/// A file skipped for its content is skipped again by the next check of the same content,
/// so the report is kept and taken as it was, notes included, instead of being made again.
#[test]
fn a_report_with_a_skipped_file_is_reused_with_its_note() {
    use std::fmt::Write as _;
    let project = Project::new();
    let mut log = String::new();
    for i in 0..40 {
        let _ = writeln!(
            log,
            "Info seq  [hh:mm:ss:mss] currentDirectory:: /home/src/{i} useCaseSensitiveFileNames:: false"
        );
    }
    project.write("src/log.js", &log);
    project.write("src/main.js", "var z = 1;\nz = z;\n");
    let note = "src/log.js could not be parsed as javascript (";
    for format in ["human", "json", "agent"] {
        // The human format keeps no report that says some files came from outside the
        // cache, so the report of the second check is the one kept.
        let first = project.tx0(&["check", "--format", format, "--timings"]);
        let second = project.tx0(&["check", "--format", format, "--timings"]);
        let third = project.tx0(&["check", "--format", format, "--timings"]);
        for run in [&first, &second, &third] {
            assert!(format!("{}{}", run.stdout, run.stderr).contains(note), "{format}: {run:?}");
        }
        assert!(first.stderr.lines().any(|l| l.starts_with("check: ")), "{format}: {}", first.stderr);
        assert!(
            !third.stderr.lines().any(|l| l.starts_with("check: ")),
            "{format}: the third check takes the kept report: {}",
            third.stderr
        );
        assert_eq!((&third.stdout, third.code), (&second.stdout, second.code), "{format}");
        let notes = |run: &Run| run.stderr.lines().filter(|l| l.contains(note)).count();
        assert_eq!(notes(&third), notes(&second), "{format}: the same notes on standard error");
    }
}
