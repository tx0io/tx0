//! The agent format and finding ids.

#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_diagnostics::{
    AgentReport, Applicability, Edit, Finding, Fix, Gone, Label, Severity, Sources, Span, Status, Summary,
    agent, finding_ids, identity, sort_findings,
};
use tx0_testkit::snapshot;

const GO: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\tif ok == true {\n\t\treturn\n\t}\n}\n";
const PY: &str = "def f(x):\n    return x is 1\n";

fn at(text: &str, needle: &str) -> Span {
    let start = text.find(needle).unwrap() as u32;
    Span::new(start, start + needle.len() as u32)
}

fn finding(path: &str, rule: &str, severity: Severity, span: Span, message: &str) -> Finding {
    Finding {
        rule: rule.into(),
        severity,
        path: path.into(),
        span,
        message: message.into(),
        labels: Vec::new(),
        notes: Vec::new(),
        fix: None,
        identity: identity(rule, "main", message, 0),
    }
}

fn sample() -> Vec<Finding> {
    let mut assign = finding(
        "main.go",
        "tx0/go:self-assignment",
        Severity::Error,
        at(GO, "x = x"),
        "`x` is assigned to itself",
    );
    assign.notes.push("an assignment of a value to itself has no effect".into());
    let line = at(GO, "\tx = x\n");
    assign.fix = Some(Fix {
        description: "remove the assignment".into(),
        applicability: Applicability::Safe,
        edits: vec![Edit { span: line, replacement: String::new() }],
    });
    assign.labels.push(Label { span: at(GO, "x := 1"), message: "declared here".into() });
    let mut literal = finding(
        "main.go",
        "tx0/go:bool-literal-comparison",
        Severity::Warning,
        at(GO, "ok == true"),
        "`ok` is compared with `true`",
    );
    literal.fix = Some(Fix {
        description: "use the value itself".into(),
        applicability: Applicability::Unsafe,
        edits: vec![Edit { span: at(GO, "ok == true"), replacement: "ok".into() }],
    });
    let is = finding(
        "lib/a.py",
        "tx0/python:is-literal",
        Severity::Note,
        at(PY, "x is 1"),
        "`is` compares with a literal",
    );
    let mut findings = vec![assign, literal, is];
    sort_findings(&mut findings);
    findings
}

fn sources() -> Sources<'static> {
    BTreeMap::from([("main.go", GO), ("lib/a.py", PY)])
}

#[test]
fn a_report_reads_top_down() {
    let findings = sample();
    let ids = finding_ids(&findings);
    let mut summary = Summary::of(&findings);
    summary.gate = Some(vec!["errors 1 > 0".into()]);
    let text = agent(&AgentReport {
        summary: &summary,
        findings: &findings,
        ids: &ids,
        status: None,
        gone: &[],
        sources: &sources(),
    });
    snapshot("agent/report", &text);
    assert!(
        text.starts_with(
            "tx0: 3 findings (1 error, 1 warning, 1 note) in 2 files; gate failed: errors 1 > 0\n"
        )
    );
}

#[test]
fn a_delta_marks_new_findings_and_lists_fixed_ones() {
    let findings = sample();
    let ids = finding_ids(&findings);
    let mut summary = Summary::of(&findings);
    summary.new = Some(1);
    summary.fixed = Some(1);
    summary.omitted = 4;
    summary.limit = 3;
    summary.known = Some(2);
    summary.gate = Some(Vec::new());
    let status = [Status::Open, Status::New, Status::Open];
    let gone = [Gone {
        id: "0123abcd".into(),
        rule: "tx0/go:unreachable-code".into(),
        path: "main.go".into(),
        line: 9,
        column: 2,
        message: "code that can never run".into(),
    }];
    let text = agent(&AgentReport {
        summary: &summary,
        findings: &findings,
        ids: &ids,
        status: Some(&status),
        gone: &gone,
        sources: &sources(),
    });
    snapshot("agent/delta", &text);
}

#[test]
fn an_empty_report_is_one_line() {
    let summary = Summary { gate: Some(Vec::new()), ..Summary::default() };
    let text = agent(&AgentReport {
        summary: &summary,
        findings: &[],
        ids: &[],
        status: None,
        gone: &[],
        sources: &sources(),
    });
    assert_eq!(text, "tx0: no findings; gate passed\n");
}

#[test]
fn long_lines_are_cut_around_the_finding() {
    let line = format!("var a = [{}];\nvar b = a == a;\n", "1, ".repeat(200));
    let text = format!("{line}{}x = x;\n", "\t".repeat(2));
    let span = at(&text, "x = x");
    let mut long =
        finding("m.js", "tx0/ts:self-assignment", Severity::Warning, span, "`x` is assigned to itself");
    long.fix = Some(Fix {
        description: "remove".into(),
        applicability: Applicability::Safe,
        edits: vec![Edit { span: at(&text, "[1, "), replacement: "[".into() }],
    });
    let middle = finding("m.js", "tx0/ts:x", Severity::Warning, Span::new(300, 302), "in the middle");
    let findings = vec![middle, long];
    let sources = BTreeMap::from([("m.js", text.as_str())]);
    let summary = Summary::of(&findings);
    let out = agent(&AgentReport {
        summary: &summary,
        findings: &findings,
        ids: &finding_ids(&findings),
        status: None,
        gone: &[],
        sources: &sources,
    });
    for line in out.lines() {
        assert!(line.chars().count() < 200, "{line}");
    }
    assert!(out.contains("    3 | \t\tx = x;\n      | \t\t^^^^^\n"), "{out}");
    assert!(out.contains("    1 | ...") && out.contains(", ...\n"), "{out}");
    assert!(out.contains("lines too long to show"), "{out}");
}
