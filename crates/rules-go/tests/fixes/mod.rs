//! Applying the fixes of a Go rule, for the tests of rules that offer them.

use tx0_diagnostics::Applicability;
use tx0_go_rules::{pack_with, rules};

/// The text after applying the fix of every finding of the rule `name`, and the
/// applicability of each fix. The round trip is checked on the way: the fixed text
/// parses, and the rule offers no fix on it any more.
///
/// # Panics
///
/// If a finding has no fix, or the round trip fails.
#[allow(dead_code)]
pub(crate) fn fixed(name: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists");
    tx0_rule::testing::fixed(&pack_with(Vec::new()), rule.as_ref(), text)
}

/// [`fixed`] for a file whose `go.mod` names the version `go`.
#[allow(dead_code)]
pub(crate) fn fixed_on(name: &str, go: &str, text: &str) -> (String, Vec<Applicability>) {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/go:{name}")).expect("rule exists");
    let setup =
        tx0_rule::testing::Setup { path: "a.go", project: Some(go), ..tx0_rule::testing::Setup::default() };
    tx0_rule::testing::fixed_as(&pack_with(Vec::new()), rule.as_ref(), text, &setup)
}
