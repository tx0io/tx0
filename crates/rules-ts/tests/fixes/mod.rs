//! Applying the fixes of a rule, for the tests of rules that offer them.

use tx0_diagnostics::Applicability;
use tx0_ts::Dialect;
use tx0_ts_rules::{pack_with, rules};

/// The text after applying the fix of every finding of the rule `name` in the given
/// dialect, and the applicability of each fix. The round trip is checked on the way: the
/// fixed text parses, and the rule offers no fix on it any more.
///
/// # Panics
///
/// If a finding has no fix, or the round trip fails.
pub(crate) fn fixed_in(dialect: Dialect, name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/ts:{name}")).expect("rule exists");
    tx0_rule::testing::fixed(&pack_with(dialect, Vec::new()), rule.as_ref(), text)
}

/// [`fixed_in`] for TypeScript.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    fixed_in(Dialect::TYPESCRIPT, name, text)
}
