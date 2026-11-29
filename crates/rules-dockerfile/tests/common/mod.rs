//! What the tests of every Dockerfile rule share.
//!
//! Comments in Dockerfiles take whole lines, so an expectation is a comment line of its
//! own, `# want "text"`, about the instruction that starts on the next line. That
//! instruction must have exactly one finding of the rule whose message contains `text`;
//! every other line must have none.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tx0_diagnostics::LineIndex;
use tx0_dockerfile_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::run;

pub(crate) fn rule(name: &str) -> Box<dyn Rule> {
    rules()
        .into_iter()
        .find(|r| r.info().id == format!("tx0/dockerfile:{name}"))
        .unwrap_or_else(|| panic!("no rule {name}"))
}

fn expectations(text: &str) -> BTreeMap<u32, String> {
    let mut wanted = BTreeMap::new();
    let lines: Vec<&str> = text.lines().collect();
    for (number, line) in lines.iter().enumerate() {
        if let Some(rest) = line.trim_start().strip_prefix("# want \"") {
            let expected = rest.strip_suffix('"').expect("a want comment ends with a quote");
            let target = (number + 1..lines.len())
                .find(|&i| !lines[i].trim_start().starts_with('#') && !lines[i].trim().is_empty())
                .expect("an instruction follows");
            wanted.insert(u32::try_from(target).unwrap(), expected.to_owned());
        }
    }
    wanted
}

fn findings(name: &str, text: &str) -> BTreeMap<u32, Vec<String>> {
    let rule = rule(name);
    let pack = pack_with(Vec::new());
    let report = run(&pack, rule.as_ref(), text);
    let lines = LineIndex::new(text);
    let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for finding in report.findings {
        found.entry(lines.position(text, finding.span.start).line).or_default().push(finding.message);
    }
    found
}

/// Checks a rule on an annotated example and on variants of it that mean the same.
pub(crate) fn example(name: &str, text: &str) {
    check(name, text);
    // A leading comment and blank lines between instructions change nothing.
    let spaced = format!("# leading comment\n\n{}", text.replace("\nFROM", "\n\nFROM"));
    check(name, &spaced);
}

fn check(name: &str, text: &str) {
    let wanted = expectations(text);
    let found = findings(name, text);
    let mut problems = String::new();
    for (line, expected) in &wanted {
        match found.get(line).map(Vec::as_slice) {
            Some([message]) if message.contains(expected.as_str()) => {}
            other => {
                let _ = writeln!(problems, "line {}: expected {expected:?}, got {other:?}", line + 1);
            }
        }
    }
    for (line, messages) in &found {
        if !wanted.contains_key(line) {
            let _ = writeln!(problems, "line {}: unexpected {messages:?}", line + 1);
        }
    }
    assert!(problems.is_empty(), "rule {name}:\n{problems}\n{text}");
}
