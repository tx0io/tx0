//! Applying the fixes of a rule, for the tests of rules that offer them.

use tx0_diagnostics::Applicability;
use tx0_rule::testing::run;
use tx0_ts::Dialect;
use tx0_ts_rules::{pack_with, rules};

/// The text after applying the fix of every finding of the rule `name` in the given
/// dialect, and the applicability of each fix.
///
/// # Panics
///
/// If a finding has no fix.
pub(crate) fn fixed_in(dialect: Dialect, name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/ts:{name}")).expect("rule exists");
    let report = run(&pack_with(dialect, Vec::new()), rule.as_ref(), text);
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
    (out, applicabilities)
}

/// [`fixed_in`] for TypeScript.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    fixed_in(Dialect::TYPESCRIPT, name, text)
}
