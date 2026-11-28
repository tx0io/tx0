use crate::syntax::{calls_named, operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Assert.True(a == b)` fails with "expected true, got false". `Assert.Equal(b, a)` fails
/// with both values, which is what one needs to find the bug.
pub(crate) struct BooleanAssertOfComparison(RuleInfo);

impl BooleanAssertOfComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-assert-of-comparison",
            Tier::All,
            Level::Warning,
            &["style"],
            "`Assert.True` or `Assert.IsTrue` is given an equality comparison, which hides both values when it fails",
        ))
    }
}

impl Default for BooleanAssertOfComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanAssertOfComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["True", "IsTrue", "False", "IsFalse"]) {
            if !call.receiver_is(&["Assert", "ClassicAssert"]) {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            if operation(arg).is_some_and(|o| o.operator == "==" || o.operator == "!=") {
                cx.report(
                    call.node,
                    "a comparison is asserted as a boolean, which hides both values on failure",
                )
                .note("use an equality assertion")
                .emit();
            }
        }
    }
}
