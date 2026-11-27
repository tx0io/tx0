//! Testing rules: annotated examples and variants that must not change the outcome.
//!
//! An example is source code with expectations in comments. A line that ends with
//! `// want "text"` must have exactly one finding of the rule on it whose message contains
//! `text`; every other line must have none.
//!
//! ```text
//! x = x // want "assigned to itself"
//! ```
//!
//! [`check_variants`] runs the same example after changes that do not change what the code
//! means, and requires the same findings with the same identities.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use tx0_config::{Effective, Level};
use tx0_diagnostics::LineIndex;
use tx0_diagnostics::suppress::Date;

use crate::{FileReport, LanguagePack, Rule, analyze_in, finish};

/// A change of source text that keeps its meaning, with a name for failure messages.
pub type Variant = (&'static str, fn(&str) -> String);

const TODAY: Date = Date { year: 2026, month: 1, day: 1 };

/// Runs one rule on `text` with its default parameters.
#[must_use]
pub fn run(pack: &LanguagePack, rule: &dyn Rule, text: &str) -> FileReport {
    run_in(pack, rule, text, None)
}

/// Runs one rule on `text` with its default parameters and the given fact of its
/// [`ProjectFile`](crate::ProjectFile).
#[must_use]
pub fn run_in(pack: &LanguagePack, rule: &dyn Rule, text: &str, project: Option<&str>) -> FileReport {
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: if info.level == Level::Off { Level::Warning } else { info.level },
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let projects = [project.map(str::to_owned)];
    finish(analyze_in(pack, &[(rule, &effective)], "example", text, &projects), "example", TODAY)
}

/// Checks the findings of `rule` on an annotated example.
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_example(pack: &LanguagePack, rule: &dyn Rule, text: &str) {
    check_example_in(pack, rule, text, None);
}

/// Checks the findings of `rule` on an annotated example, with the given fact of its
/// [`ProjectFile`](crate::ProjectFile).
///
/// # Panics
///
/// With a list of every missing, unexpected or mismatched finding.
pub fn check_example_in(pack: &LanguagePack, rule: &dyn Rule, text: &str, project: Option<&str>) {
    let lines = LineIndex::new(text);
    let mut wanted: BTreeMap<u32, String> = BTreeMap::new();
    for (number, line) in text.lines().enumerate() {
        if let Some((_, rest)) = line.rsplit_once("// want \"") {
            let expected = rest.strip_suffix('"').expect("a `// want` comment ends with a quote");
            wanted.insert(u32::try_from(number).unwrap_or(u32::MAX), expected.to_owned());
        }
    }
    let report = run_in(pack, rule, text, project);
    let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for finding in &report.findings {
        found.entry(lines.position(text, finding.span.start).line).or_default().push(finding.message.clone());
    }
    let mut problems = String::new();
    for (line, expected) in &wanted {
        match found.get(line).map(Vec::as_slice) {
            Some([message]) if message.contains(expected.as_str()) => {}
            Some(messages) => {
                let _ = writeln!(
                    problems,
                    "line {}: expected one finding with {expected:?}, got {messages:?}",
                    line + 1
                );
            }
            None => {
                let _ =
                    writeln!(problems, "line {}: expected a finding with {expected:?}, got none", line + 1);
            }
        }
    }
    for (line, messages) in &found {
        if !wanted.contains_key(line) {
            let _ = writeln!(problems, "line {}: unexpected {messages:?}", line + 1);
        }
    }
    assert!(problems.is_empty(), "rule {} on its example:\n{problems}", rule.info().id);
}

/// Checks that `rule` reports the same findings, with the same identities, after each
/// change in `variants` is applied to `text`. Each variant is a function from the original
/// text to one with the same meaning.
///
/// # Panics
///
/// Naming the first variant that changes the outcome.
pub fn check_variants(pack: &LanguagePack, rule: &dyn Rule, text: &str, variants: &[Variant]) {
    let identities = |text: &str| -> Vec<(String, tx0_fingerprint::Fingerprint)> {
        let mut out: Vec<_> =
            run(pack, rule, text).findings.into_iter().map(|f| (f.message, f.identity)).collect();
        out.sort();
        out
    };
    let original = identities(text);
    for (name, change) in variants {
        let changed = change(text);
        assert_eq!(
            identities(&changed),
            original,
            "rule {}: the variant `{name}` changed the findings",
            rule.info().id
        );
    }
}
