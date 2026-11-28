use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use super::support::limit;
use super::test_code::test_methods;
use crate::syntax::Call;

/// A test with many assertions checks many things at once; the first failure hides the
/// rest, and the test's name cannot describe them all.
///
/// Counted are calls whose name starts with `assert`, and `verify` calls. Reported is a
/// test method with more than the parameter `max`, 25 by default.
pub(crate) struct ManyAssertionsInTest(RuleInfo);

impl ManyAssertionsInTest {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "many-assertions-in-test",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a test method makes more assertions than the limit, so a failure says little about which behaviour broke",
            &[("max", ParamValue::Integer(25), "the most assertion calls a test method may make")],
        ))
    }
}

impl Default for ManyAssertionsInTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyAssertionsInTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        for method in test_methods(cx) {
            let count = method
                .descendants()
                .filter_map(Call::of)
                .filter(|c| c.name.text().starts_with(b"assert") || c.named("verify"))
                .count();
            if count > max {
                found.push(method);
            }
        }
        for method in found {
            cx.report(
                method.child(tx0_java::kind::NAME).unwrap_or(method),
                format!("this test makes more than {max} assertions"),
            )
            .emit();
        }
    }
}
