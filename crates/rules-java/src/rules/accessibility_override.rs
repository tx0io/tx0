use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, TRUE_KW};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::unparen;

/// `field.setAccessible(true)` lets the code read and write private members of other
/// classes, past the checks the language makes. It ties the code to the internals of those
/// classes and, with a security manager or strong encapsulation of modules, breaks at run
/// time.
///
/// Frameworks and tests do this on purpose, so the rule is in the strict tier.
pub(crate) struct AccessibilityOverride(RuleInfo);

impl AccessibilityOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "accessibility-override",
            Tier::Strict,
            Level::Warning,
            &["security", "smell"],
            "reflection is told to ignore the access modifiers of a member",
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

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = calls_named(cx, &["setAccessible", "trySetAccessible"])
            .into_iter()
            .filter(|(_, call)| {
                call.receiver.is_some()
                    && (call.named("trySetAccessible")
                        || call.arguments().last().map(unparen).is_some_and(|a| {
                            a.kind() == LITERAL && a.first_token().is_some_and(|t| t.kind() == TRUE_KW)
                        }))
            })
            .map(|(node, _)| node)
            .collect();
        for node in found {
            cx.report(node, "reflection is allowed to bypass access modifiers here").emit();
        }
    }
}
