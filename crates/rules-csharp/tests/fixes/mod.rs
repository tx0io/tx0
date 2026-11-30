//! Applying the fixes of a C# rule, for the tests of rules that offer them.

use tx0_csharp_rules::{pack_with, rules};
use tx0_diagnostics::Applicability;

/// The text after applying the fix of every finding of the rule `name`, and the
/// applicability of each fix. The round trip is checked on the way: the fixed text
/// parses, and the rule offers no fix on it any more.
///
/// # Panics
///
/// If no finding has a fix, or the round trip fails.
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule =
        rules().into_iter().find(|r| r.info().id == format!("tx0/csharp:{name}")).expect("rule exists");
    tx0_rule::testing::fixed(&pack_with(Vec::new()), rule.as_ref(), text)
}
