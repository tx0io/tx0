//! Fixes that broke code in real projects. Their rules are outside tier `default`, so each
//! fix they offer is unsafe and applied only on request, whatever the rule says of it.

use tx0_diagnostics::Applicability;
use tx0_rust_rules::pack_with;

use crate::common::rule;

/// The applicabilities of the fixes `name` offers on `text`, after checking that the rule
/// is outside tier `default`.
fn applicabilities(name: &str, text: &str) -> Vec<Applicability> {
    let rule = rule(name);
    assert_ne!(rule.info().tier, tx0_config::Tier::Default, "{name}");
    let report = tx0_rule::testing::run(&pack_with(Vec::new()), rule.as_ref(), text);
    report.findings.iter().filter_map(|f| f.fix.as_ref().map(|fix| fix.applicability)).collect()
}

#[test]
fn len_zero_comparison_in_is_empty_itself() {
    // `self.is_empty()` in the body of `is_empty` calls itself.
    let text = "struct S(Vec<u8>);\n\nimpl S {\n    fn len(&self) -> usize {\n        self.0.len()\n    }\n\n    fn is_empty(&self) -> bool {\n        self.len() == 0\n    }\n}\n";
    assert!(!applicabilities("len-zero-comparison", text).contains(&Applicability::Safe));
}

#[test]
fn cmp_compared_with_ordering_in_partial_eq() {
    // `self == other` in the body of `PartialEq::eq` calls itself.
    let text = "use std::cmp::Ordering;\n\nstruct S(u32);\n\nimpl PartialEq for S {\n    fn eq(&self, other: &Self) -> bool {\n        self.cmp(other) == Ordering::Equal\n    }\n}\n";
    assert!(!applicabilities("cmp-compared-with-ordering", text).contains(&Applicability::Safe));
}
