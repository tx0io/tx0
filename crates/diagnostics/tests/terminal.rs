//! The human format for terminals, at two widths, with and without colors. Escape bytes
//! are written as `␛` in the golden files, so they read as text and diff line by line.

#![allow(clippy::cast_possible_truncation)]

use std::collections::BTreeMap;

use tx0_diagnostics::{
    Applicability, Edit, Finding, Fix, Label, Look, Severity, Sources, Span, finding_ids, identity,
    sort_findings, terminal,
};
use tx0_testkit::snapshot;

const GO: &str = "package main\n\nfunc main() {\n\tx := 1\n\tx = x\n\tif ok == true {\n\t\treturn\n\t}\n\tconn.Close()\n}\n";
const PY: &str = "def f(x):\n    return x is 1\n\n\nvalue = compute_the_answer(first_argument, second_argument, third_argument) or fallback_value_for_when_nothing_is_found\n";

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
    assign.fix = Some(Fix {
        description: "remove the assignment".into(),
        applicability: Applicability::Safe,
        edits: vec![Edit { span: at(GO, "\tx = x\n"), replacement: String::new() }],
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
    let close = finding(
        "main.go",
        "tx0/go:unchecked-error",
        Severity::Warning,
        at(GO, "conn.Close()"),
        "the error returned by Close is ignored, so a failed close that loses buffered writes goes unnoticed",
    );
    let is = finding(
        "lib/a.py",
        "tx0/python:is-literal",
        Severity::Note,
        at(PY, "x is 1"),
        "`is` compares with a literal",
    );
    let long = finding(
        "lib/a.py",
        "tx0/python:long-or",
        Severity::Note,
        at(PY, "fallback_value_for_when_nothing_is_found"),
        "the fallback is never used",
    );
    let mut findings = vec![assign, literal, close, is, long];
    sort_findings(&mut findings);
    findings
}

fn sources() -> Sources<'static> {
    BTreeMap::from([("main.go", GO), ("lib/a.py", PY)])
}

fn visible(text: &str) -> String {
    text.replace('\x1b', "␛")
}

#[test]
fn findings_are_grouped_by_file_at_each_width() {
    let findings = sample();
    let ids = finding_ids(&findings);
    for width in [80, 120] {
        for color in [false, true] {
            let look = Look { color, width, links: None };
            let text = terminal(&findings, &ids, &sources(), &look);
            let name = format!("terminal-{width}{}", if color { "-color" } else { "" });
            snapshot(&name, &visible(&text));
            if !color {
                assert!(!text.contains('\x1b'), "{name}");
                // Source lines are cut to the width; messages may run longer and wrap.
                for line in text.lines().filter(|l| l.contains(" │ ")) {
                    assert!(line.chars().count() <= width, "{name}: {line}");
                }
            }
        }
    }
}

#[test]
fn paths_become_hyperlinks_when_asked() {
    let findings = sample();
    let ids = finding_ids(&findings);
    let look = Look { color: false, width: 100, links: Some("file://box/my%20tree/") };
    let text = terminal(&findings[..1], &ids[..1], &sources(), &look);
    assert!(
        text.starts_with("\x1b]8;;file://box/my%20tree/lib/a.py\x1b\\lib/a.py\x1b]8;;\x1b\\\n"),
        "{}",
        visible(&text)
    );
    assert!(
        text.contains("\x1b]8;;file://box/my%20tree/lib/a.py\x1b\\2:12\x1b]8;;\x1b\\"),
        "{}",
        visible(&text)
    );
}

#[test]
fn a_narrow_terminal_moves_the_rule_below_the_message() {
    let findings = sample();
    let ids = finding_ids(&findings);
    let text = terminal(&findings, &ids, &sources(), &Look::plain(40));
    assert!(text.contains("\n    tx0/go:self-assignment\n"), "{text}");
}
