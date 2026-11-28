use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{calls_named, unparen};

/// `field.setAccessible(true)` switches off the access checks of the language for a
/// private or protected member: the code can then read and change state that its class
/// keeps to itself, break its invariants, and depend on internals that change without
/// notice (CWE-284).
///
/// Reported is every `setAccessible(true)` and every `trySetAccessible()`; frameworks need
/// them, so the rule is in the strict tier.
pub(crate) struct AccessibilityOverride(RuleInfo);

impl AccessibilityOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "accessibility-override",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-284"],
            "reflection switches off the access checks of a member",
        ))
    }
}

impl Default for AccessibilityOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AccessibilityOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["setAccessible", "trySetAccessible"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["setAccessible", "trySetAccessible"]) {
            if call.receiver.is_none() {
                continue;
            }
            let on = if call.named("trySetAccessible") {
                call.arguments().next().is_none()
            } else {
                call.named("setAccessible")
                    && call.arguments().last().map(unparen).is_some_and(|a| {
                        a.kind() == LITERAL && a.first_token().is_some_and(|t| t.kind() == TRUE_KW)
                    })
            };
            if !on {
                continue;
            }
            cx.report(expr, "the access checks of this member are switched off")
                .note("code that reaches into private state breaks when that state changes")
                .emit();
        }
    }
}
