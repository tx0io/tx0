use crate::syntax::{bool_value, calls_named, is_null};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Assert.Equal(null, x)` and `Assert.AreEqual(true, x)` work, but `Assert.Null(x)` and
/// `Assert.True(x)` say what is checked and give clearer messages.
pub(crate) struct EqualityAssertOfNullOrBool(RuleInfo);

impl EqualityAssertOfNullOrBool {
    pub(crate) fn new() -> Self {
        Self(info(
            "equality-assert-of-null-or-bool",
            Tier::All,
            Level::Warning,
            &["style"],
            "an equality assertion compares with `null`, `true` or `false`, where a dedicated assertion reads better",
        ))
    }
}

impl Default for EqualityAssertOfNullOrBool {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualityAssertOfNullOrBool {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Equal", "AreEqual", "NotEqual", "AreNotEqual"]) {
            if !call.receiver_is(&["Assert", "ClassicAssert"]) {
                continue;
            }
            let Some(first) = call.arguments().next() else { continue };
            let what = if is_null(first) {
                "null"
            } else if let Some(b) = bool_value(first) {
                if b { "true" } else { "false" }
            } else {
                continue;
            };
            cx.report(call.node, format!("an equality assertion compares with `{what}`"))
                .note("use the dedicated assertion")
                .emit();
        }
    }
}
