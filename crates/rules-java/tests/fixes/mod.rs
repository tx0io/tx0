//! Applying the fixes of a rule, for the tests of rules that offer them.

use tx0_diagnostics::Applicability;
use tx0_java_rules::{pack_with, rules};
use tx0_rule::testing::run;

/// The text after applying the fix of every finding of the rule `name`, and the
/// applicability of each fix.
///
/// # Panics
///
/// If a finding has no fix, or the fixed text does not parse.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/java:{name}")).expect("rule exists");
    let report = run(&pack_with(Vec::new()), rule.as_ref(), text);
    let mut out = text.to_owned();
    let mut applicabilities = Vec::new();
    for finding in report.findings.iter().rev() {
        let fix = finding.fix.as_ref().expect("every finding has a fix");
        applicabilities.push(fix.applicability);
        for edit in fix.edits.iter().rev() {
            out.replace_range(edit.span.start as usize..edit.span.end as usize, &edit.replacement);
        }
    }
    applicabilities.reverse();
    assert!(tx0_java::parse(out.as_bytes()).errors().is_empty(), "the fixed text does not parse:\n{out}");
    (out, applicabilities)
}
