use crate::syntax::{bool_value, calls_named};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Assert.True(true)` never fails and checks nothing; `Assert.True(false)` always fails
/// without saying why, where `Assert.Fail("reason")` would. Both are usually placeholders or
/// leftovers.
pub(crate) struct ConstantAssertion(RuleInfo);

impl ConstantAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-assertion",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an assertion checks a literal, `Assert.True(true)` or the like, so it can never fail or always fails",
        ))
    }
}

impl Default for ConstantAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["True", "IsTrue", "False", "IsFalse"]) {
            if !call.receiver_is(&["Assert", "ClassicAssert"]) {
                continue;
            }
            if let Some(value) = call.arguments().next().and_then(bool_value) {
                let effect = if value == (call.named("True") || call.named("IsTrue")) {
                    "never fails"
                } else {
                    "always fails"
                };
                cx.report(call.node, format!("this assertion of a literal {effect}")).emit();
            }
        }
    }
}
