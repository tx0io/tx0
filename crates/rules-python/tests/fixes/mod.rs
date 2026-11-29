//! Applying the fixes of a rule, for the tests of rules that offer them.

use tx0_diagnostics::Applicability;
use tx0_python_rules::{pack_with, rules};

/// The text after applying the fix of every finding of the rule `name`, and the
/// applicability of each fix. The round trip is checked on the way: the fixed text
/// parses, and the rule offers no fix on it any more.
///
/// # Panics
///
/// If a finding has no fix, or the round trip fails.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule =
        rules().into_iter().find(|r| r.info().id == format!("tx0/python:{name}")).expect("rule exists");
    tx0_rule::testing::fixed(&pack_with(Vec::new()), rule.as_ref(), text)
}
