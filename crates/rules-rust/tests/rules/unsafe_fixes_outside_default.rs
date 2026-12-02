//! Suggestions that broke code in real projects: inside the method that the suggested form
//! would call, the rules report nothing, since the result would call itself forever.

use tx0_rust_rules::pack_with;

use crate::common::rule;

/// The findings of `name` on `text`; inside the method it would call, a rule reports nothing.
fn findings(name: &str, text: &str) -> Vec<tx0_diagnostics::Finding> {
    tx0_rule::testing::run(&pack_with(Vec::new()), rule(name).as_ref(), text).findings
}

#[test]
fn len_zero_comparison_in_is_empty_itself() {
    // `self.is_empty()` in the body of `is_empty` calls itself.
    let text = "struct S(Vec<u8>);\n\nimpl S {\n    fn len(&self) -> usize {\n        self.0.len()\n    }\n\n    fn is_empty(&self) -> bool {\n        self.len() == 0\n    }\n}\n";
    assert!(findings("len-zero-comparison", text).is_empty());
}

#[test]
fn cmp_compared_with_ordering_in_partial_eq() {
    // `self == other` in the body of `PartialEq::eq` calls itself.
    let text = "use std::cmp::Ordering;\n\nstruct S(u32);\n\nimpl PartialEq for S {\n    fn eq(&self, other: &Self) -> bool {\n        self.cmp(other) == Ordering::Equal\n    }\n}\n";
    assert!(findings("cmp-compared-with-ordering", text).is_empty());
}
