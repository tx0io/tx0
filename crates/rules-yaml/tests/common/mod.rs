//! What the tests of every YAML rule share.
//!
//! A line that must have a finding ends with `# want "text"`. What a document is depends on
//! the path of its file, so each example names one: a workflow lives under
//! `.github/workflows/`, a Compose file is named `compose.yaml`.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tx0_config::{Effective, Level};
use tx0_diagnostics::LineIndex;
use tx0_rule::Rule;
use tx0_yaml_rules::{pack_with, rules};

pub(crate) fn rule(id: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/{id}")).unwrap_or_else(|| panic!("no rule {id}"))
}

fn findings(id: &str, path: &str, text: &str) -> BTreeMap<u32, Vec<String>> {
    let rule = rule(id);
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let pack = pack_with(Vec::new());
    let analysis = tx0_rule::analyze(&pack, &[(rule.as_ref(), &effective)], path, text);
    let lines = LineIndex::new(text);
    let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for finding in analysis.findings {
        found.entry(lines.position(text, finding.span.start).line).or_default().push(finding.message);
    }
    found
}

fn check(id: &str, path: &str, text: &str) {
    let mut wanted = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if let Some((_, rest)) = line.rsplit_once("# want \"") {
            wanted.insert(
                u32::try_from(number).unwrap(),
                rest.strip_suffix('"').expect("a closing quote").to_owned(),
            );
        }
    }
    let found = findings(id, path, text);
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
    assert!(problems.is_empty(), "rule {id} on {path}:\n{problems}\n{text}");
}

/// Checks a rule on an annotated example and on variants that mean the same.
pub(crate) fn example(id: &str, path: &str, text: &str) {
    check(id, path, text);
    check(id, path, &format!("# leading comment\n---\n{text}"));
}
